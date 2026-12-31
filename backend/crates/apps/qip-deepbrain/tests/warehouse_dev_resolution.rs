//! The dev deep brain resolves outcomes on its committed configuration
//! (R12-DATA-8127, ADR 0240).
//!
//! On the committed dev manifest (`infrastructure/gitops/envs/dev/deepbrain.yaml`,
//! plus the release-step warehouse manifest patch that turns the sink on) the
//! node runs its default in-process synthetic exchange: no tape, no replay and
//! no connector. This test drives `node::run_with` over that environment
//! lookup, with the synthetic exchange's own step of 300 seconds taken from
//! `QIP_CYCLE_INTERVAL_SECONDS`, and asks the question nobody had computed:
//! does a committed dev deep brain resolve a claim and hand it to the
//! warehouse sink, and after how much feed time?
//!
//! The answer it records: the first claim the committed synthetic arm opens
//! (cycle 2, 12 hours in) carries a 20-day horizon (anomaly kind
//! `horizon_for`), so it resolves at 492 hours of feed time; the test steps
//! the clock to that instant and cycle 3 grades it. The warehouse sink is
//! built from the same dev lookup, with the two Google credentials pointed at
//! the loopback stub below.
//!
//! Mutations (each fired): skip `sink.ship(...)` in `node.rs` — no upload or
//! load request reaches the stub; change `STAGING_PREFIX` in `warehouse.rs` —
//! the upload object name and load source URI leave the expiring prefix.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)]

use qip_core::{Clock, Context, Duration, ManualClock, Timestamp};
use qip_deepbrain::config::DeepBrainConfig;
use qip_deepbrain::evolution::{EvolutionConfig, EvolutionEngine};
use qip_deepbrain::node::{self, Loops};
use qip_deepbrain::status::NodeStatus;
use qip_deepbrain::warehouse::{OUTCOMES_TABLE, OutcomeSink, STAGING_PREFIX};
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_storage::{ChainArchive, MemoryKeyValueStore};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Feed time the committed synthetic arm needs for its first resolved claim:
/// the first claim opens at cycle 2 (12 hours in) with a 20-day horizon (the
/// anomaly kind's `horizon_for`), so it resolves at 492 hours of feed time.
/// The test steps the clock to that instant in three cycles: one normal
/// 12-hour step to open the claim at cycle 2, then one step of its 480-hour
/// horizon to cycle 3, which grades it.
const DEV_CLAIM_CYCLE: usize = 2;
const DEV_CLAIM_HORIZON_HOURS: i64 = 480;
const DEV_FEED_HOURS_TO_FIRST_GRADE: i64 = 12 + DEV_CLAIM_HORIZON_HOURS;
const DEV_CYCLES_TO_FIRST_GRADE: usize = 3;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

/// Read the `env:` entries of a RunService manifest (or of a patch's added
/// lines): each `- name: X` followed by its `value: Y` line. Quotes around a
/// value are stripped; comments are ignored.
fn env_pairs(text: &str) -> BTreeMap<String, String> {
    let mut pairs = BTreeMap::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let stripped = line.trim_start_matches(['+', ' ']);
        if let Some(name) = stripped.strip_prefix("- name:") {
            let name = name.trim().trim_matches(['\'', '"']).to_string();
            for value_line in lines.iter().skip(index + 1).take(3) {
                let value_stripped = value_line.trim_start_matches(['+', ' ']);
                if let Some(value) = value_stripped.strip_prefix("value:") {
                    let value = value.trim();
                    let value = value
                        .strip_prefix('\'')
                        .and_then(|v| v.strip_suffix('\''))
                        .or_else(|| value.strip_prefix('"').and_then(|v| v.strip_suffix('"')))
                        .unwrap_or(value);
                    pairs.insert(name.clone(), value.to_string());
                    break;
                }
                if value_stripped.starts_with("- name:") {
                    break;
                }
            }
        }
        index += 1;
    }
    pairs
}

/// The dev deep brain's environment as the release step leaves it: the
/// committed manifest plus the added lines of the warehouse manifest patch.
fn dev_lookup() -> BTreeMap<String, String> {
    let mut pairs = env_pairs(&read("infrastructure/gitops/envs/dev/deepbrain.yaml"));
    let patch = read(
        "docs/archive/blueprint/lanes/wave1204-B133-R12-DATA-8127-warehouse-manifest-protected.patch",
    );
    let added: String = patch
        .lines()
        .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
        .map(|line| format!("{}\n", &line[1..]))
        .collect();
    pairs.extend(env_pairs(&added));
    pairs
}

#[derive(Clone, Debug)]
struct Request {
    target: String,
    body: serde_json::Value,
    raw: Vec<u8>,
}

struct Server {
    address: String,
    stop: Arc<AtomicBool>,
    requests: Arc<Mutex<Vec<Request>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    /// Answer the n-th request with the n-th body, repeating the last.
    fn script(bodies: Vec<&'static str>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
        let address = listener
            .local_addr()
            .unwrap_or_else(|e| panic!("{e}"))
            .to_string();
        listener
            .set_nonblocking(true)
            .unwrap_or_else(|e| panic!("{e}"));
        let stop = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (thread_stop, thread_requests) = (stop.clone(), requests.clone());
        let handle = std::thread::spawn(move || {
            let mut served = 0usize;
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                        if let Some(request) = read_request(&stream) {
                            thread_requests
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .push(request);
                        }
                        let body = bodies
                            .get(served)
                            .or(bodies.last())
                            .copied()
                            .unwrap_or("{}");
                        served += 1;
                        respond(stream, body);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            address,
            stop,
            requests,
            handle: Some(handle),
        }
    }

    fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    fn requests(&self) -> Vec<Request> {
        self.requests
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let target = line.split_whitespace().nth(1)?.to_string();
    let mut headers = BTreeMap::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? == 0 {
            break;
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    let declared: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; declared];
    reader.read_exact(&mut body).ok()?;
    Some(Request {
        target,
        body: serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null),
        raw: body,
    })
}

fn respond(mut stream: TcpStream, body: &str) {
    let out = format!(
        "HTTP/1.1 200 X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(out.as_bytes());
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

const UPLOADED: &str = "{}";
const RUNNING: &str = r#"{"status":{"state":"RUNNING"}}"#;

fn start() -> Timestamp {
    Timestamp::from_secs(1_798_761_600)
}

/// On the committed dev environment lookup, the node's default synthetic
/// exchange forms a claim at 12 hours and resolves it at 492 hours of feed
/// time (20.5 days) and hands it to the warehouse sink, which stages the batch
/// under the expiring prefix and submits a pending load.
///
/// Mutations: skip `sink.ship(...)` in `node.rs` — the stub receives no
/// request, and the staged-object assertion fails; break `STAGING_PREFIX` in
/// `warehouse.rs` — the upload name and load source URI leave
/// `warehouse-staging/resolved_outcomes/`.
#[test]
fn a_dev_configured_deep_brain_resolves_an_outcome_and_stages_it_at_the_claim_horizon() {
    let manifest = dev_lookup();
    // Premises read from the committed dev manifest and the release patch:
    // the cycle cadence the synthetic step follows, the warehouse arm's names,
    // and no tape, replay or connector that would replace the default
    // exchange.
    assert_eq!(
        manifest
            .get("QIP_CYCLE_INTERVAL_SECONDS")
            .map(String::as_str),
        Some("300"),
        "dev's cycle cadence is not the 300 s the bound is stated on"
    );
    assert_eq!(
        manifest.get("QIP_BIGQUERY_DATASET").map(String::as_str),
        Some("qip_dev_research"),
        "the warehouse manifest patch did not add the dataset"
    );
    assert_eq!(
        manifest
            .get("QIP_BIGQUERY_STAGING_BUCKET")
            .map(String::as_str),
        Some("qip-dev-segments-us-east4"),
        "the warehouse manifest patch did not add the staging bucket"
    );
    assert_eq!(
        STAGING_PREFIX, "warehouse-staging/",
        "the expiring prefix modules/data puts the 7-day lifecycle on is not warehouse-staging/"
    );
    assert_eq!(
        OUTCOMES_TABLE, "resolved_outcomes",
        "the table this test reads is not resolved_outcomes"
    );
    for absent in [
        "QIP_DEEPBRAIN_TAPE_PATH",
        "QIP_DEEPBRAIN_REPLAY_PATH",
        "QIP_CONNECTOR_SOURCE",
    ] {
        assert!(
            !manifest.contains_key(absent),
            "dev names {absent}, so the default synthetic exchange is not the arm this test measured"
        );
    }
    let dev_config = DeepBrainConfig::parse(&manifest)
        .unwrap_or_else(|e| panic!("the committed dev deep brain config is invalid: {e}"));
    assert_eq!(
        dev_config.cycle_interval,
        Duration::from_secs(300),
        "premise: the dev config carries the 300 s cadence"
    );
    let mut node_config = dev_config;
    // The loop would otherwise sleep a full 300 s cadence between cycles; the
    // synthetic exchange keeps dev's 300 s step below, so only the wall-clock
    // sleep is shortened for the test, as the other run-loop tests do.
    node_config.cycle_interval = Duration::from_millis(1);
    node_config.max_cycles = Some(DEV_CYCLES_TO_FIRST_GRADE as u64);
    // Step the clock: 12 hours into cycle 2 so the first claim opens, then
    // its 20-day horizon so cycle 3 runs at the instant it resolves.
    let step_hours = |completed: usize| -> i64 {
        if completed == DEV_CLAIM_CYCLE - 1 {
            12
        } else if completed == DEV_CLAIM_CYCLE {
            DEV_CLAIM_HORIZON_HOURS
        } else {
            0
        }
    };

    let server = Server::script(vec![UPLOADED, RUNNING]);
    let manual = Arc::new(ManualClock::new(start()));
    let clock: Arc<dyn Clock> = manual.clone();
    let mut lookup = manifest;
    // The Google endpoint and credential are the only test doubles: the
    // project, dataset, bucket and location are the dev manifest's own.
    lookup.insert("QIP_GCP_ENDPOINT".to_string(), server.url());
    lookup.insert(
        "QIP_GCP_ACCESS_TOKEN".to_string(),
        "test-token-value".to_string(),
    );
    let lookup_fn = |name: &str| lookup.get(name).cloned();
    let mut sink = OutcomeSink::from_lookup(&lookup_fn, clock.clone())
        .unwrap_or_else(|e| panic!("the dev lookup did not build a warehouse sink: {e}"))
        .expect("the dev manifest names a warehouse after the release patch");
    let evolution_config = EvolutionConfig::from_lookup(&lookup_fn)
        .unwrap_or_else(|e| panic!("the dev lookup did not build the evolution config: {e}"));

    let catalogue_text = read("data/datasets/universe.json");
    let catalogue = qip_financial::catalogue::load(&catalogue_text, start())
        .unwrap_or_else(|e| panic!("the committed universe loads: {e}"))
        .universe;
    let platform_config = PlatformConfig::default();
    let seed = platform_config.seed;
    let (universe, environment) = qip_deepbrain::reference::node_assembly(
        catalogue,
        false,
        false,
        seed,
        Duration::from_secs(300),
        start(),
    )
    .unwrap_or_else(|e| panic!("the dev default arm assembles: {e}"));
    let environment = environment.expect("no tape or replay means the synthetic exchange");
    let context = Context::new(clock.clone(), seed);
    let mut platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mut engine = EvolutionEngine::over_synthetic(evolution_config, environment, seed, start())
        .unwrap_or_else(|e| panic!("{e}"));
    let roster = qip_deepbrain::roster::clear(start()).unwrap_or_else(|e| panic!("{e}"));
    let status = Arc::new(Mutex::new(NodeStatus::opening(
        &roster,
        &node_config,
        start(),
    )));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut cycles = 0;
    let mut staged = 0usize;
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &Arc::new(AtomicBool::new(false)),
        &clock,
        0,
        Some(&mut engine),
        Loops {
            warehouse: Some(&mut sink),
            ..Loops::default()
        },
        |outcome| {
            cycles += 1;
            assert!(
                outcome.side_failures.is_empty(),
                "cycle {cycles} side failures: {:?}",
                outcome.side_failures
            );
            if let Some(round) = &outcome.warehouse {
                staged += round.staged;
            }
            // Cycle 1 starts at hour 0; the step after it puts cycle 2 at
            // hour 12 where the first claim opens; the step after cycle 2 is
            // its 480-hour horizon, so cycle 3 runs at hour 492.
            let hours = step_hours(cycles);
            if hours > 0 {
                manual.advance(Duration::from_hours(hours));
            }
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(
        cycles, DEV_CYCLES_TO_FIRST_GRADE,
        "the run did not complete the cycles the bound is stated over"
    );
    assert_eq!(DEV_FEED_HOURS_TO_FIRST_GRADE, 492);
    assert_eq!(
        clock.now().as_secs(),
        start().as_secs() + DEV_FEED_HOURS_TO_FIRST_GRADE * 3600,
        "premise: the last cycle ran at the claim horizon"
    );
    assert!(
        !platform.evaluations().is_empty(),
        "the committed dev deep brain resolved no outcome at 492 feed hours, so \
         nothing reaches the warehouse on the committed configuration"
    );
    assert!(
        sink.pending(platform.evaluations()) > 0,
        "the resolved outcome was not left pending in the warehouse sink"
    );
    assert!(
        staged >= 1,
        "the run loop never staged a batch into the warehouse sink"
    );

    let requests = server.requests();
    let upload = requests
        .iter()
        .find(|request| request.target.starts_with("/upload/storage/v1/b/"))
        .unwrap_or_else(|| panic!("no staged upload reached the stub: {requests:?}"));
    assert!(
        upload
            .target
            .contains("name=warehouse-staging%2Fresolved_outcomes"),
        "the staged object left the expiring prefix warehouse-staging/resolved_outcomes/: {}",
        upload.target
    );
    let load = requests
        .iter()
        .find(|request| request.target == "/bigquery/v2/projects/algorik-qip-dev/jobs")
        .unwrap_or_else(|| panic!("no load job was submitted: {requests:?}"));
    let source = load.body["configuration"]["load"]["sourceUris"][0]
        .as_str()
        .unwrap_or_else(|| panic!("the load names no source: {}", load.body));
    assert!(
        source.starts_with("gs://qip-dev-segments-us-east4/warehouse-staging/resolved_outcomes/"),
        "the load source left the dev bucket and expiring prefix: {source}"
    );
    let lines: Vec<serde_json::Value> = String::from_utf8(upload.raw.clone())
        .expect("utf-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON object per line"))
        .collect();
    assert!(
        lines.iter().any(|line| line.get("hypothesis_id").is_some()),
        "the staged batch carries no graded thesis: {lines:?}"
    );
    assert!(
        requests
            .iter()
            .all(|request| !request.target.contains("insertAll")),
        "a streaming insert reached the stub: {requests:?}"
    );
}
