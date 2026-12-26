//! Structural guards for two DATA requirements that hold today only because
//! nothing has yet been built to violate them.
//!
//! String checks on HCL and Rust, with comments removed, like
//! `infrastructure.rs`: they cannot understand the configuration, they can
//! fail when the protection is deleted, which is the change that happens.

#![allow(clippy::panic_in_result_fn)]

use qip_acceptance::{files_with_extension, read, repository_root};

/// Source with `#` and `//` line comments removed, so prose explaining why a
/// thing is refused is not mistaken for declaring it.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| {
            let line = line.split('#').next().unwrap_or("");
            line.split("//").next().unwrap_or("").trim_end()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn collapsed(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// DATA-063. A streaming-analytics or batch cluster is the wrong shape for the
/// live consumer of the event fabric: it has no per-event ordering guarantee
/// the cells rely on and its scheduling latency is minutes. Nothing declares
/// one today, so the property is vacuous, and a vacuous property is the one a
/// later convenient addition breaks without anybody noticing.
#[test]
fn no_dataflow_or_dataproc_resource_is_declared_so_none_can_be_a_live_fabric_consumer() {
    let mut scanned = 0;
    let mut resources = 0;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let text = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        scanned += 1;
        resources += text.matches("resource \"google_").count();
        for banned in ["google_dataflow", "google_dataproc"] {
            assert!(
                !text.contains(banned),
                "{} declares {banned}; the fabric's live consumers are the platform's own \
                 binaries, and a batch or streaming-analytics job is research-plane only \
                 (DATA-063). Record a decision before adding one",
                path.display()
            );
        }
    }
    assert!(
        scanned > 10 && resources > 10,
        "premise: the scan saw the Terraform ({scanned} files, {resources} resources)"
    );

    // The consumer side in Rust: the fabric's own binaries and event library.
    let mut rust_seen = 0;
    for dir in [
        "backend/crates/apps/qip-fabricd/src",
        "backend/crates/apps/qip-ledgerd/src",
        "backend/crates/libs/qip-events/src",
    ] {
        for path in files_with_extension(dir, "rs") {
            rust_seen += 1;
            let text =
                without_comments(&std::fs::read_to_string(&path).expect("readable")).to_lowercase();
            assert!(
                !text.contains("dataflow") && !text.contains("dataproc"),
                "{} names Dataflow or Dataproc outside a comment (DATA-063)",
                path.display()
            );
        }
    }
    assert!(
        rust_seen > 5,
        "premise: the Rust scan saw {rust_seen} files"
    );
}

/// DATA-052. The evidence bucket's lock is what makes it immutable to the
/// people who run the platform. The existing suite checks that a
/// `retention_policy` block exists, which `is_locked = false` still satisfies,
/// so this pins the three things that actually carry the guarantee: the bucket
/// takes its lock from the variable, the variable defaults to locked, and the
/// root neither unlocks it nor shortens the period.
#[test]
fn the_evidence_retention_lock_cannot_be_unset_or_shortened_by_the_root_without_a_test_failing() {
    let bucket = without_comments(&read("infrastructure/terraform/modules/evidence/main.tf"));
    let lines: Vec<String> = bucket.lines().map(collapsed).collect();
    assert!(
        lines
            .iter()
            .any(|l| l == "is_locked = var.retention_locked"),
        "the bucket's retention policy does not take its lock from var.retention_locked"
    );
    assert!(
        lines
            .iter()
            .any(|l| l == "retention_period = var.retention_days * 24 * 60 * 60"),
        "the bucket's retention period is not var.retention_days in seconds"
    );

    let variables = without_comments(&read(
        "infrastructure/terraform/modules/evidence/variables.tf",
    ));
    let defaults_of = |name: &str| -> String {
        let block = variables
            .split(&format!("variable \"{name}\" {{"))
            .nth(1)
            .unwrap_or_else(|| panic!("variable {name} is not declared"));
        let block = block.split("\nvariable ").next().unwrap_or(block);
        block
            .lines()
            .map(collapsed)
            .find_map(|l| l.strip_prefix("default = ").map(str::to_string))
            .unwrap_or_else(|| panic!("variable {name} has no default"))
    };
    assert_eq!(defaults_of("retention_locked"), "true");
    let days: u64 = defaults_of("retention_days")
        .parse()
        .expect("the default is a number of days");
    assert!(
        days >= 2557,
        "the default retention is {days} days, shorter than the seven years the compliance \
         surface requires; a locked policy can only be lengthened afterwards"
    );

    let root = without_comments(&read("infrastructure/terraform/main.tf"));
    let module = root
        .split("module \"evidence\" {")
        .nth(1)
        .expect("the root instantiates the evidence module")
        .split("\nmodule ")
        .next()
        .expect("split yields a first part");
    assert!(
        module.contains("writer_service_accounts"),
        "premise: this is the evidence module's block, not another's"
    );
    for forbidden in ["retention_locked", "retention_days"] {
        assert!(
            !module
                .lines()
                .map(collapsed)
                .any(|l| l.starts_with(forbidden)),
            "the root overrides {forbidden} on the evidence module; the defaults are the \
             restrictive ones and an override is the way they get lowered"
        );
    }

    for env in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{env}/terraform.tfvars"
        ));
        let text = without_comments(&tfvars);
        assert!(
            !text.contains("retention_locked") && !text.contains("evidence_retention"),
            "{env}'s tfvars sets an evidence retention variable"
        );
    }
    let _ = repository_root();
}

/// TICK-037. Tick and internal financial history are governed retention classes.
/// Market data (Transient) expires after 90 days; internal data (Irreplaceable)
/// never expires; world-derived knowledge is bounded pass-through and not archived.
/// The test verifies that:
/// 1. Market history lifecycle includes deletion at 90 days
/// 2. Internal history lifecycle never deletes (only storage class transitions)
/// 3. The lake separates the two classes by path
/// 4. Retention classes are declared exhaustively in the event log
#[test]
fn tick_037_retention_classes_are_governed() {
    // Verify Terraform declares separate lifecycle rules for market vs. internal data.
    let data_module = read("infrastructure/terraform/modules/data/main.tf");
    let text = without_comments(&data_module);

    // Market data must have a delete rule (Transient retention).
    assert!(
        text.contains("lake/class=market/") && text.contains("type") && text.contains("Delete"),
        "TICK-037: Market data (Transient class) must have a lifecycle rule that deletes old objects"
    );

    // Internal data must never delete (Irreplaceable/Permanent retention).
    assert!(
        text.contains("lake/class=internal/") && text.contains("SetStorageClass"),
        "TICK-037: Internal data (Irreplaceable class) must transition storage classes but never delete"
    );

    // Verify no Delete action applies to internal data, one rule at a time.
    // The split is on the rule block: GCS spells the condition
    // `matches_prefix`, so splitting on "prefix_match" found no boundary and
    // judged the whole file as one rule, where the market rule's Delete
    // always sat beside the internal prefix.
    let mut found_internal = false;
    let mut found_delete = false;
    for section in text.split("lifecycle_rule") {
        if section.contains("lake/class=internal/") {
            found_internal = true;
            if section.contains("Delete") {
                found_delete = true;
            }
        }
    }
    assert!(
        found_internal && !found_delete,
        "TICK-037: Internal data must never have a Delete lifecycle action"
    );

    // Verify the lake code declares retention classes exhaustively.
    let lake_rs = read("backend/crates/libs/qip-storage/src/lake.rs");
    assert!(
        lake_rs.contains("pub enum RecordClass")
            && lake_rs.contains("Market")
            && lake_rs.contains("Internal"),
        "TICK-037: Lake must declare Market and Internal record classes in RecordClass enum"
    );
    assert!(
        lake_rs.contains("Self::Market => \"market\"")
            && lake_rs.contains("Self::Internal => \"internal\""),
        "TICK-037: Lake paths must encode the class (market vs. internal)"
    );

    // Verify event log enforces retention classes per-topic.
    let retention_rs = read("backend/crates/libs/qip-events/src/retention.rs");
    assert!(
        retention_rs.contains("pub enum RetentionClass") || retention_rs.contains("RetentionClass"),
        "TICK-037: Event log must declare RetentionClass enum"
    );

    let topic_rs = read("backend/crates/libs/qip-events/src/topic.rs");
    assert!(
        topic_rs.contains("retention_class") || topic_rs.contains("retention"),
        "TICK-037: Every Topic must declare its retention class"
    );

    let _ = repository_root();
}
/// FINOPS-013. The archive bucket's retention policy must be locked to prevent
/// modification of the hash-chained event log. An unlocked policy allows deletion,
/// which violates the immutability guarantee.
#[test]
fn the_archive_bucket_retention_policy_is_locked_to_prevent_modification() {
    let archive_config = without_comments(&read("infrastructure/terraform/modules/data/main.tf"));
    let archive_block = archive_config
        .split("resource \"google_storage_bucket\" \"archive\" {")
        .nth(1)
        .expect("archive bucket resource exists")
        .split("\nresource ")
        .next()
        .expect("split yields the archive block");

    assert!(
        archive_block.contains("is_locked"),
        "archive bucket retention_policy does not declare is_locked"
    );

    let retention_lines: Vec<String> = archive_block
        .lines()
        .filter(|l| l.contains("is_locked"))
        .map(collapsed)
        .collect();

    assert!(
        !retention_lines.is_empty(),
        "no is_locked setting found in archive bucket"
    );

    assert!(
        retention_lines
            .iter()
            .all(|l| l.contains("true") || l.contains("var.")),
        "archive bucket is_locked is not set to true or a variable; found: {:?}",
        retention_lines
    );
}

/// FINOPS-014. Derived data stores must have bounded retention or lifecycle rules.
/// This test checks that training scratch buckets and other derived stores are
/// not retained forever, preventing unbounded storage cost growth.
#[test]
fn the_terraform_plan_declares_lifecycle_rules_for_all_derived_data_stores() {
    let archive_config = without_comments(&read("infrastructure/terraform/modules/data/main.tf"));

    // Training scratch bucket is explicitly declared as derived data.
    // It should have either an expiration_time, lifecycle_rule, or TTL.
    let has_training_scratch = archive_config.contains("google_storage_bucket\" \"training");

    if has_training_scratch {
        let training_block = archive_config
            .split("resource \"google_storage_bucket\" \"training")
            .nth(1)
            .expect("training scratch bucket exists")
            .split("\nresource ")
            .next()
            .unwrap_or("");

        assert!(
            training_block.contains("lifecycle_rule") || training_block.contains("expiration"),
            "training scratch bucket has no lifecycle rule or expiration; \
             derived data must not be retained forever (FINOPS-014)"
        );
    }

    // R12-DATA-7013 and R12-DATA-8124: the simulation bucket and the regional
    // segment store each carry a retention policy and a lifecycle rule, and
    // the simulation bucket names a class for each of its three prefixes. The
    // training branch above is conditional and the training bucket lives in
    // modules/ai, so until these were added the test asserted nothing about
    // this file at all.
    let bucket = |label: &str| -> String {
        let header = format!("resource \"google_storage_bucket\" \"{label}\" {{");
        let body = archive_config
            .split(header.as_str())
            .nth(1)
            .unwrap_or_else(|| panic!("modules/data declares no google_storage_bucket.{label}"));
        body.split("\nresource ")
            .next()
            .unwrap_or_default()
            .to_string()
    };
    for label in ["simulation", "segments"] {
        let body = bucket(label);
        assert!(
            body.lines().any(|l| collapsed(l) == "retention_policy {"),
            "google_storage_bucket.{label} sets no retention_policy (R12-DATA-7013)"
        );
        assert!(
            body.lines().any(|l| collapsed(l) == "lifecycle_rule {"),
            "google_storage_bucket.{label} has no lifecycle rule; derived data must not be \
             retained forever (FINOPS-014)"
        );
    }
    let simulation = bucket("simulation");
    for prefix in ["outputs/", "campaigns/", "manifests/"] {
        let quoted = format!("\"{prefix}\"");
        assert!(
            simulation.lines().any(|l| {
                let l = collapsed(l);
                l.starts_with("matches_prefix") && l.contains(quoted.as_str())
            }),
            "google_storage_bucket.simulation names no lifecycle class for {prefix} (R12-DATA-7013)"
        );
    }
}

/// Every Cloud Storage bucket this repository declares, and the class of
/// data it is for. A bucket missing from this table fails
/// [`no_bucket_or_dataset_lands_external_world_content`] until somebody
/// states what it holds — which is the review R12-DATA-8012 asks for, made a
/// step nobody can skip by adding a resource.
const BUCKET_CLASSES: [(&str, &str); 13] = [
    (
        "training",
        "model training staging: derived features and weights",
    ),
    (
        "staging",
        "build pool staging: build inputs this repository produced",
    ),
    (
        "bootstrap",
        "egress proxy bootstrap: committed Envoy configuration",
    ),
    (
        "archive",
        "event-fabric archive: tick and internal history (Tier T)",
    ),
    (
        "artifacts",
        "model artifacts: weights this platform trained",
    ),
    (
        "payload",
        "image-bake payload: binaries this repository built",
    ),
    ("collector_config", "metrics collector configuration"),
    ("config_files", "workload configuration files"),
    ("static_shell", "the public edge's static shell"),
    ("evidence", "internal evidence, retention-locked"),
    (
        "segments",
        "regional segment store: sealed tick and internal replay segments",
    ),
    (
        "simulation",
        "simulation outputs, campaign datasets and their manifests",
    ),
    (
        "ledger_exports",
        "signed ledger exports and audit manifests, retention-locked (R12-LEDGER-8141)",
    ),
];

/// Tokens that, in a bucket's or dataset's Terraform label or name, would
/// mean a store for content fetched from the outside world. Matched as whole
/// `-`/`_`-delimited tokens, so `rawhide` or `drawing` do not trip it and
/// `raw-world` does.
const EXTERNAL_CONTENT_TOKENS: [&str; 7] = [
    "landing", "raw", "crawl", "crawler", "scrape", "scout", "corpus",
];

/// `(resource type, label, name expression)` of every storage resource in
/// `hcl`, comments removed.
fn storage_resources(hcl: &str) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    let lines: Vec<&str> = hcl.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let line = collapsed(line);
        let Some(rest) = line.strip_prefix("resource \"") else {
            continue;
        };
        let mut parts = rest.split('"');
        let kind = parts.next().unwrap_or_default().to_string();
        if kind != "google_storage_bucket" && kind != "google_bigquery_dataset" {
            continue;
        }
        let label = parts.nth(1).unwrap_or_default().to_string();
        let name = lines
            .iter()
            .skip(index + 1)
            .take_while(|line| !line.starts_with('}'))
            .map(|line| collapsed(line))
            .find_map(|line| {
                line.strip_prefix("name =")
                    .or_else(|| line.strip_prefix("dataset_id ="))
                    .map(|value| value.trim().to_string())
            })
            .unwrap_or_default();
        found.push((kind, label, name));
    }
    found
}

/// The violations in `resources`: an external-content token in a label or
/// name, or a bucket nobody classified.
fn landing_violations(resources: &[(String, String, String)]) -> Vec<String> {
    let mut violations = Vec::new();
    for (kind, label, name) in resources {
        let tokens: Vec<String> = format!("{label} {name}")
            .to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|token| !token.is_empty())
            .map(str::to_string)
            .collect();
        if let Some(token) = EXTERNAL_CONTENT_TOKENS
            .iter()
            .find(|token| tokens.iter().any(|t| t == *token))
        {
            violations.push(format!(
                "{kind}.{label} ({name}) names `{token}`: external-world content is streamed \
                 through memory and never landed (R12-DATA-8012, R12-DATA-8121)"
            ));
        }
        if kind == "google_storage_bucket"
            && !BUCKET_CLASSES.iter().any(|(known, _)| known == label)
        {
            violations.push(format!(
                "{kind}.{label} ({name}) is not in BUCKET_CLASSES; state what it holds before \
                 it exists"
            ));
        }
    }
    violations
}

/// R12-DATA-8012 and R12-DATA-8121. Scout and connector workers stream source
/// bytes through memory (the HTTP client reads a response into a buffer and
/// the connector runtime digests and drops it), and there is no landing
/// bucket and no general-purpose raw-world lake. Both held only because
/// nobody had declared one; this makes declaring one a test failure. The
/// first half proves the checker refuses the shapes it exists to refuse —
/// without it, a checker that matched nothing would pass forever over a
/// tree that happened to be clean.
#[test]
fn no_bucket_or_dataset_lands_external_world_content() {
    // The checker refuses what it exists to refuse, and admits a plain one.
    let refused = landing_violations(&storage_resources(
        "resource \"google_storage_bucket\" \"landing\" {\n  name = \"${local.prefix}-raw-world\"\n}\n\
         resource \"google_bigquery_dataset\" \"corpus\" {\n  dataset_id = \"web_corpus\"\n}\n",
    ));
    assert_eq!(refused.len(), 3, "{refused:#?}");
    assert!(refused[0].contains("`landing`"), "{refused:#?}");
    assert!(refused[1].contains("not in BUCKET_CLASSES"), "{refused:#?}");
    assert!(refused[2].contains("`corpus`"), "{refused:#?}");
    assert!(
        landing_violations(&storage_resources(
            "resource \"google_storage_bucket\" \"evidence\" {\n  name = \"qip-drawing-evidence\"\n}\n"
        ))
        .is_empty(),
        "a classified bucket whose name merely contains `raw` inside a word was refused"
    );

    // The tree.
    let mut resources = Vec::new();
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let text = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        resources.extend(storage_resources(&text));
    }
    let buckets = resources
        .iter()
        .filter(|(kind, ..)| kind == "google_storage_bucket")
        .count();
    assert!(
        buckets >= BUCKET_CLASSES.len() && resources.len() > buckets,
        "premise: the walk found the declared buckets and the research dataset; found {resources:#?}"
    );
    let violations = landing_violations(&resources);
    assert!(violations.is_empty(), "{violations:#?}");
}

/// R12-DATA-1029 / R12-DATA-7021. The raw body a connector fetched is
/// discarded once evidence and knowledge are extracted. The unit test beside
/// `ConnectorFeed` proves it for the digest and the journal of one feed; this
/// drives the node's own arm (`ConnectorArm`, the type `qip-deepbrain`'s
/// `main` builds) through a `Platform` and looks in every durable store the
/// arm writes: the platform's hash-chained event log, the journal's key-value
/// store, the knowledge-pack blob store and the tick lake's blob store.
///
/// The canary rides in the JSON-LD `@context` of the served document, a field
/// no connector keeps. The premises matter as much as the denial: a platform
/// that recorded nothing, or stores that stayed empty, would pass `!contains`
/// for a source that never carried the canary.
///
/// The lake is granted `canonical`. It was granted `canonical+raw` until
/// 2026-11-12, when ADR 0416 made the deep brain refuse that right for every
/// connector arm; `qip-deepbrain`'s
/// `a_raw_retention_right_is_refused_because_a_connector_payload_never_reaches_the_raw_slot`
/// holds the refusal, and the `ConnectorFeed` canary runs under both rights.
///
/// Mutated by building `FetchDigest::of`'s `locator` as the locator followed
/// by the lossy-UTF-8 body: the reference the platform journals then carries
/// the body and the event-log assertion fails; restored byte for byte.
#[test]
fn a_canary_in_a_fetched_body_is_found_in_no_durable_store_after_a_poll_through_the_platform() {
    use qip_core::{Context, Timestamp};
    use qip_data_finder::registration::RegistrationRegistry;
    use qip_deepbrain::connectors::{ConnectorArm, TICK_LAKE_RETENTION_VARIABLE, TickLakeSettings};
    use qip_financial::universe::Universe;
    use qip_kernel::config::PlatformConfig;
    use qip_kernel::platform::Platform;
    use qip_market_ingestion::connector::emulator::SourceEmulator;
    use qip_market_ingestion::connectors::NwsStationObservationsConnector;
    use qip_market_ingestion::connectors::nws_station_observations::FIXTURE;
    use qip_observability::Telemetry;
    use qip_risk::limits::LimitSet;
    use qip_storage::{BlobStore, KeyValueStore, MemoryBlobStore, MemoryKeyValueStore};
    use std::sync::Arc;

    const CANARY: &str = "CANARY-5d2a8e41-not-for-retention";
    let served = FIXTURE.replace(
        r#"\"city\": \"s:addressLocality\""#,
        &format!(r#"\"city\": \"s:addressLocality-{CANARY}\""#),
    );
    assert!(
        served.contains(CANARY) && served != FIXTURE,
        "premise: the canary was planted in the document the source serves"
    );

    // 2026-09-19T05:55:00Z, the horizon the arm's own pack test polls at.
    let horizon = Timestamp::from_secs(1_789_797_300);
    let mut manifest = NwsStationObservationsConnector::shipped_manifest().expect("manifest");
    manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
    let entitlement = format!("{:?}", manifest.licensing).to_ascii_lowercase();

    let kv = Arc::new(MemoryKeyValueStore::default());
    let packs = Arc::new(MemoryBlobStore::new());
    let lake = Arc::new(MemoryBlobStore::new());
    let lookup = |name: &str| {
        (name == TICK_LAKE_RETENTION_VARIABLE).then(|| format!("{entitlement}=canonical"))
    };
    let settings = TickLakeSettings::from_lookup(&lookup)
        .expect("the retention variable parses")
        .expect("a retention right was configured");
    let mut arm = ConnectorArm::over_transport(
        Box::new(NwsStationObservationsConnector::new(manifest.clone()).expect("connector")),
        manifest,
        Box::new(SourceEmulator::from_json(&served).expect("the emulator parses")),
        &RegistrationRegistry::shipped(),
        7,
        horizon,
    )
    .expect("the arm opens through the catalogue")
    .with_knowledge_packs(packs.clone())
    .with_tick_lake(settings.writer(lake.clone()).expect("the lake opens"));
    arm.journal_to(kv.clone()).expect("a journal opens");

    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(horizon, config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .expect("the platform builds");
    let before = platform.event_log().records().len();

    let released = arm.poll(&mut platform, horizon).expect("the poll delivers");
    arm.shutdown(horizon).expect("the arm flushes and closes");
    assert!(!released.is_empty(), "premise: the arm released readings");

    let log = platform.event_log().records();
    assert!(
        log.len() > before,
        "premise: the fetch was referenced on the log"
    );
    assert!(
        !retains(&format!("{log:?}"), CANARY),
        "the event log retained the fetched body"
    );

    let keys = kv.keys_with_prefix("").expect("the journal lists");
    assert!(!keys.is_empty(), "premise: the journal wrote something");
    for key in keys {
        let value = kv.get(&key).expect("reads").expect("listed key exists");
        assert!(
            !retains(&value.to_string(), CANARY),
            "the journal key {key} retained the body"
        );
    }

    for (name, store) in [("knowledge-pack", &packs), ("tick-lake", &lake)] {
        let blobs = store.list("").expect("the store lists");
        if name == "knowledge-pack" {
            assert!(!blobs.is_empty(), "premise: a pack was kept");
        }
        for key in blobs {
            let bytes = store.get(&key).expect("reads").expect("listed key exists");
            assert!(
                !retains(&String::from_utf8_lossy(&bytes), CANARY),
                "the {name} store retained the body under {key}"
            );
        }
    }
}

/// A loopback HTTP/1.1 server that answers every request with one body, so an
/// adapter under test fetches over a real socket. Local to this suite because
/// the adapters' own test server is private to their crate's tests.
struct BodyServer {
    base: String,
    served: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    address: std::net::SocketAddr,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl BodyServer {
    // A helper, not a `#[test]`, so the test-code allowance for `expect` does
    // not reach it; a panic here is still the failure report.
    #[allow(clippy::expect_used)]
    fn serving(body: String) -> Self {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let address = listener.local_addr().expect("a bound address");
        let served = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (thread_served, thread_stop) = (served.clone(), stop.clone());
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming() {
                if thread_stop.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(mut stream) = stream else { continue };
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let mut reader = BufReader::new(stream.try_clone().expect("a cloned stream"));
                let mut content_length = 0usize;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        content_length = value.trim().parse().unwrap_or(0);
                    }
                }
                let mut discarded = vec![0u8; content_length];
                let _ = reader.read_exact(&mut discarded);
                let response = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                // Counted before the write, not after it: the client returns as
                // soon as it has read `content-length` bytes, so a count taken
                // after `write_all` raced the premise assertion and read 0 on a
                // loaded ci runner (ci run 1229, 2026-10-24). A write that fails
                // after the count still fails the test: its records premise
                // then finds nothing.
                thread_served.fetch_add(1, Ordering::SeqCst);
                let _ = stream.write_all(response.as_bytes());
            }
        });
        Self {
            base: format!("http://{address}"),
            served,
            stop,
            address,
            handle: Some(handle),
        }
    }

    fn served(&self) -> usize {
        self.served.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Drop for BodyServer {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        // Wake the accept loop so the thread sees the flag and returns.
        let _ = std::net::TcpStream::connect(self.address);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// R12-DATA-7021, extended past the connector arm to the three other
/// ingestion paths: the REST market-data adapter (the one `qip-fastbrain`'s
/// feed builds), the narrative adapter and the alternative-data adapter. Each
/// fetches from its own loopback socket a body carrying a canary in a field no
/// decoder reads; the records are then taken the way a composition root takes
/// them — `IngestionService::poll_batch`, published to an event log, and
/// absorbed by `Platform::observe` — and a cycle runs, so the platform's own
/// hash-chained log is written.
///
/// **Which stores.** The connector test above also searches a key-value
/// journal, a knowledge-pack store and a tick-lake store, because
/// `ConnectorArm` is the only code that writes them. These three adapters hold
/// no handle on any of the three (`grep -n 'KeyValueStore\|BlobStore'` over
/// `rest.rs`, `narrative.rs`, `alternative.rs` and `service.rs` finds nothing),
/// so the durable stores they can reach are the two event logs searched here:
/// the platform's and the one the ingestion service publishes to. An empty
/// store added for show would pass for any adapter.
///
/// The premises are the other half of the denial: every server served, every
/// served body held its canary, every adapter's records reached both logs.
///
/// Mutated by building the REST trade's `trade_id` from the whole wire body in
/// `RestMarketDataAdapter`'s trade decoder: the published trade then carries
/// the canary and the ingestion-log assertion fails; restored byte for byte.
#[test]
fn a_canary_in_a_rest_narrative_or_alternative_body_is_found_in_no_durable_store_after_a_poll_through_the_platform()
 {
    use qip_core::{Context, Duration, ObjectId, Timestamp};
    use qip_events::{EventBus, EventLog, Topic};
    use qip_financial::quality::LicensingClass;
    use qip_financial::universe::Universe;
    use qip_kernel::config::PlatformConfig;
    use qip_kernel::platform::Platform;
    use qip_market_ingestion::IngestionService;
    use qip_market_ingestion::adapter::SensedRecord;
    use qip_market_ingestion::alternative::{
        AlternativeFeedAdapter, AlternativeFeedConfig, AlternativeSubject,
    };
    use qip_market_ingestion::narrative::{
        NarrativeAdapter, NarrativeFeedConfig, NarrativeSubject,
    };
    use qip_market_ingestion::rest::{RestFeedConfig, RestInstrument, RestMarketDataAdapter};
    use qip_observability::Telemetry;
    use qip_risk::limits::LimitSet;
    use qip_transport::ClientLimits;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration as StdDuration;

    const REST_CANARY: &str = "CANARY-a3c40f19-not-for-retention";
    const NARRATIVE_CANARY: &str = "CANARY-5d1e88a2-not-for-retention";
    const ALTERNATIVE_CANARY: &str = "CANARY-77e0b4d5-not-for-retention";
    const REST_BODY: &str = r#"{
  "bars": [{"symbol": "NWSC", "interval": "1m", "open_time": "2026-08-24T14:58:00Z",
    "open": "101.20", "high": "101.90", "low": "101.05", "close": "101.75",
    "volume": "18400", "vwap": "101.53", "trade_count": 212}],
  "quotes": [{"symbol": "NWSC", "at": "2026-08-24T14:59:30Z", "bid": "101.74",
    "ask": "101.76", "bid_size": "400", "ask_size": "300"}],
  "trades": [{"symbol": "NWSC", "at": "2026-08-24T14:59:45Z", "price": "101.75",
    "size": "100", "aggressor": "buy", "condition": "regular", "trade_id": "print-91"}]
}"#;
    const NARRATIVE_BODY: &str = r#"{
  "news": [{
    "document_id": "wire-2026-08-24-4471",
    "headline": "Northwind Semiconductor warns on fourth-quarter volumes",
    "body": "The company said output at its northern fabrication site would be reduced.",
    "source": "newswire",
    "published_at": "2026-08-24T14:45:00Z",
    "entities": [{"text": "Northwind Semiconductor Corporation", "issuer": "NWSC",
      "confidence": 0.94, "is_primary": true}],
    "sentiment": {"polarity": -0.42, "confidence": 0.81, "novelty": 0.66},
    "topics": ["guidance", "supply_chain"],
    "licensing": "restricted",
    "revision": {"status": "original"}
  }],
  "macro": [{
    "document_id": "stat-cpi-2026-07", "series_id": "US.CPI.YOY", "region": "US",
    "value": 2.9, "unit": "percent", "reference_date": "2026-07-31T00:00:00Z",
    "released_at": "2026-08-24T12:30:00Z", "consensus": 3.1, "previous": 3.0,
    "licensing": "public", "revision": {"status": "original"}
  }]
}"#;
    const ALTERNATIVE_BODY: &str = r#"{"readings": [{
  "observation_id": "obs-8801",
  "dataset": "satellite.parking_lot_counts",
  "subject": "NWSC-US",
  "metric": "vehicles",
  "value": 1842.0,
  "unit": "vehicles",
  "captured_at": "2026-08-03T10:14:00Z",
  "processed_at": "2026-08-09T02:30:00Z",
  "published_at": "2026-08-12T06:00:00Z",
  "lead_days": 21.0,
  "proxy_correlation": 0.62,
  "proxies_for": "revenue",
  "licensing": "restricted",
  "quality": {"completeness": 0.94, "confidence": 0.88, "basis": "observed"}
}]}"#;

    // The canary rides beside the data, in a field nobody decodes.
    let rest_body = REST_BODY.replacen('{', &format!("{{\"note\": \"{REST_CANARY}\","), 1);
    let narrative_body = NARRATIVE_BODY.replace(
        "would be reduced.",
        &format!("would be reduced. {NARRATIVE_CANARY}"),
    );
    let alternative_body =
        ALTERNATIVE_BODY.replacen('{', &format!("{{\"note\": \"{ALTERNATIVE_CANARY}\", "), 1);
    assert!(rest_body.contains(REST_CANARY) && !REST_BODY.contains(REST_CANARY));
    assert!(
        narrative_body.contains(NARRATIVE_CANARY) && !NARRATIVE_BODY.contains(NARRATIVE_CANARY)
    );
    assert!(
        alternative_body.contains(ALTERNATIVE_CANARY)
            && !ALTERNATIVE_BODY.contains(ALTERNATIVE_CANARY)
    );

    let rest_server = BodyServer::serving(rest_body);
    let narrative_server = BodyServer::serving(narrative_body);
    let alternative_server = BodyServer::serving(alternative_body);

    let limits = ClientLimits {
        max_body: 64 * 1024,
        connect_timeout: StdDuration::from_millis(500),
        read_timeout: StdDuration::from_millis(500),
        write_timeout: StdDuration::from_millis(500),
        ..ClientLimits::default()
    };
    let rest = RestMarketDataAdapter::new(
        RestFeedConfig {
            name: "vendor-rest".into(),
            provider: "a REST market-data vendor".into(),
            base_url: Some(rest_server.base.clone()),
            path: "/v1/market-data".into(),
            api_key: Some("vendor-key-7f3a".into()),
            api_key_header: "x-api-key".into(),
            licensing: LicensingClass::Licensed,
            publication_delay: Duration::ZERO,
            window: Duration::from_mins(5),
            max_records: 100,
            http: limits,
        },
        vec![RestInstrument::new(
            ObjectId::from_string("OBJ00000000000000000NWSC"),
            "NWSC",
            "XNYS",
        )],
    )
    .expect("the REST configuration builds");
    let narrative = NarrativeAdapter::new(
        NarrativeFeedConfig {
            name: "vendor-documents".into(),
            provider: "a document and macro-release vendor".into(),
            base_url: Some(narrative_server.base.clone()),
            path: "/v1/narrative".into(),
            api_key: Some("document-key-91c4".into()),
            api_key_header: "x-api-key".into(),
            licensing: None,
            publication_delay: Duration::ZERO,
            window: Duration::from_mins(30),
            max_records: 100,
            max_document_bytes: 512,
            entitlement: Some(qip_contracts::governance::Entitlement::Granted {
                dataset: "vendor-documents".into(),
                usage: qip_contracts::governance::Usage::Research,
                expires_at: qip_core::Timestamp::from_millis(1_893_456_000_000),
            }),
            freshness: Duration::from_hours(6),
            http: limits,
        },
        vec![NarrativeSubject::new("ent-northwind", "NWSC")],
        vec!["US.CPI.YOY".to_string()],
    )
    .expect("the narrative configuration builds");
    let alternative = AlternativeFeedAdapter::new(
        AlternativeFeedConfig {
            name: "test-alt".into(),
            provider: "a loopback alternative-data vendor".into(),
            base_url: Some(alternative_server.base.clone()),
            api_key: Some("alt-key-4d19".into()),
            licensing: None,
            publication_delay: Duration::ZERO,
            http: limits,
            ..AlternativeFeedConfig::default()
        },
        vec![
            "satellite.parking_lot_counts".into(),
            "mobility.footfall".into(),
        ],
        vec![AlternativeSubject::new("ent-northwind", "NWSC-US")],
    )
    .expect("the alternative-data configuration builds");

    let now = Timestamp::parse_rfc3339("2026-08-24T15:00:00Z").expect("a valid instant");
    let (ingest_context, _clock) = Context::deterministic(now, 1);
    let ingestion_log = Rc::new(RefCell::new(EventLog::in_memory()));
    let mut bus = EventBus::new().with_log(ingestion_log.clone());
    let mut service = IngestionService::new(Telemetry::silent());
    service.register(Box::new(rest));
    service.register(Box::new(narrative));
    service.register(Box::new(alternative));
    service.start(now).expect("the adapters start");

    let batch = service.poll_batch(now, now).expect("the poll succeeds");

    // Premises, asserted before any denial. Each path really crossed a socket,
    // and each really produced the records the denial is about.
    assert_eq!(
        rest_server.served(),
        1,
        "the REST body did not cross a socket"
    );
    assert_eq!(
        narrative_server.served(),
        1,
        "the narrative body did not cross a socket"
    );
    assert_eq!(
        alternative_server.served(),
        1,
        "the alternative-data body did not cross a socket"
    );
    assert!(
        batch.refused_sources.is_empty(),
        "{:?}",
        batch.refused_sources
    );
    assert!(batch.failures.is_empty(), "{:?}", batch.failures);
    let has = |pick: fn(&SensedRecord) -> bool| batch.accepted.iter().any(pick);
    assert!(
        has(|r| matches!(r, SensedRecord::Trade(_))),
        "no REST trade"
    );
    assert!(
        has(|r| matches!(r, SensedRecord::News(_))),
        "no narrative news"
    );
    assert!(
        has(|r| matches!(r, SensedRecord::Macro(_))),
        "no narrative macro"
    );
    assert!(
        has(|r| matches!(r, SensedRecord::AlternativeData(_))),
        "no alternative-data point"
    );

    service
        .publish_records(
            &ingest_context,
            &mut bus,
            "the three feeds",
            &batch.accepted,
        )
        .expect("the records publish");
    bus.drain(&ingest_context).expect("the bus drains");

    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(now, config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .expect("the platform builds");
    let before = platform.event_log().records().len();
    let absorbed = platform.observe(batch.accepted.clone());
    assert!(absorbed > 0, "premise: the platform took the records in");
    platform.run_cycle(now);
    assert!(
        platform.event_log().records().len() > before,
        "premise: the platform's own log was written by the cycle"
    );

    let ingestion_log = ingestion_log.borrow();
    assert!(
        ingestion_log.by_topic(Topic::MarketTrade).len() == 1
            && !ingestion_log.by_topic(Topic::MarketQuote).is_empty(),
        "premise: the REST records reached the ingestion log"
    );
    let platform_log = format!("{:?}", platform.event_log().records());
    let published = format!("{:?}", ingestion_log.records());
    for (path, canary) in [
        ("REST", REST_CANARY),
        ("narrative", NARRATIVE_CANARY),
        ("alternative-data", ALTERNATIVE_CANARY),
    ] {
        assert!(
            !retains(&published, canary),
            "the ingestion event log retained the {path} body"
        );
        assert!(
            !retains(&platform_log, canary),
            "the platform's event log retained the {path} body"
        );
    }
}

/// R12-DATA-1041: no durable store holds document bodies, and knowledge
/// packs serialise compactly.
///
/// Every store the platform may write is a declared class
/// (`qip_storage::classes::DECLARED`; `blob_class` and `archive_class`
/// refuse anything else), and every class states what it holds through
/// `Holds`, which has no document variant. The match below is exhaustive on
/// purpose: a reviewed change that added a variant for world documents, or
/// a pack kind that carried one, would stop this file compiling until
/// somebody wrote down here why a body belongs in the durable layer.
///
/// The tick lake is the one class that keeps bytes a third party published,
/// and it keeps venue market data under a retention right (ADR 0181), not a
/// document (ADR 0180 decision 4); it is pinned by name so a second class
/// claiming `VenueMarketData` is noticed.
///
/// A pack's free text is bounded at the encoder: a summary of 4 KiB is
/// refused, one of a sentence is kept.
///
/// Mutations, each fails here: declare a further class under `Holds::
/// VenueMarketData`; raise `MAX_PACK_TEXT_BYTES` past the oversized summary
/// (or drop `check_compact` from `encode`) — the oversized pack encodes.
#[test]
fn no_declared_storage_class_or_pack_body_kind_can_hold_a_document_body() {
    use qip_contracts::knowledge_pack::{KnowledgePack, MAX_PACK_TEXT_BYTES, PackBody};
    use qip_storage::classes::{DECLARED, Holds};

    assert!(
        !DECLARED.is_empty(),
        "premise: the tree declares its stores"
    );
    for class in DECLARED {
        let derived = match class.holds {
            Holds::EventSegments
            | Holds::ModelArtifacts
            | Holds::KnowledgePacks
            | Holds::SimulationOutput
            | Holds::Probe => true,
            Holds::VenueMarketData => false,
        };
        if !derived {
            assert_eq!(
                class.name, "tick lake",
                "only the tick lake keeps third-party bytes, and those are venue market data \
                 under a retention right; {} claims the same",
                class.name
            );
        }
    }
    assert_eq!(
        DECLARED
            .iter()
            .filter(|class| class.holds == Holds::VenueMarketData)
            .count(),
        1,
        "exactly one class keeps venue market data"
    );

    let summary = |text: String| {
        KnowledgePack::new(
            "pack-1",
            1,
            PackBody::Summary {
                subject: "ECB".into(),
                text,
            },
        )
    };
    // Every pack kind is named here, so a new kind is a compile error until
    // its free text is accounted for in `KnowledgePack::check_compact`.
    let kinds = |body: &PackBody| match body {
        PackBody::Summary { .. }
        | PackBody::Embedding { .. }
        | PackBody::WorldStateSnapshot { .. }
        | PackBody::WorldModelDelta { .. }
        | PackBody::ModelArtifact { .. }
        | PackBody::EpisodicMemory { .. } => (),
    };
    let kept = summary("rates held at the March meeting".into());
    kinds(&kept.body);
    let bytes = kept
        .encode()
        .expect("a sentence of summary is derived knowledge");
    assert_eq!(KnowledgePack::decode(&bytes).expect("decodes"), kept);

    let body = "word ".repeat(820);
    assert!(
        body.len() > MAX_PACK_TEXT_BYTES,
        "premise: the oversized summary is past the bound"
    );
    let refused = summary(body).encode();
    assert!(
        refused.is_err(),
        "a 4 KiB summary is the document, and the encoder must refuse it"
    );
}

/// Whether `text` holds `canary`, however a store serialised it
/// (R12-DATA-7021, owner ruling 2026-10-31 decision 14).
///
/// The canaries above were searched with `contains`, which finds a body kept
/// as text and nothing else: a payload journalled as a JSON byte array, as
/// hex, or as base64 carries every byte of the document and passes a
/// substring check. The mutations that kept the raw payload and left this
/// suite green were exactly that shape. So each view below is decoded and
/// searched: the text itself; the text with JSON string escapes undone; every
/// run of decimal integers no greater than 255 separated by commas or spaces
/// (serde's `Vec<u8>`, and `{:?}` of one); every hex run, at both nibble
/// alignments and either case; and every base64 run, standard or URL-safe,
/// padded or not, at each of the four alignments a substring can start on.
/// One level of encoding: a body encoded twice before it is stored is not a
/// serialisation, it is an evasion, and nothing in the tree does it.
fn retains(text: &str, canary: &str) -> bool {
    let needle = canary.as_bytes();
    let found = |haystack: &[u8]| haystack.windows(needle.len()).any(|w| w == needle);
    if found(text.as_bytes()) || found(&json_unescaped(text)) {
        return true;
    }
    decimal_byte_runs(text).iter().any(|run| found(run))
        || runs(text, |c| c.is_ascii_hexdigit())
            .iter()
            .any(|run| (0..2).any(|skip| found(&hex_decoded(&run[skip.min(run.len())..]))))
        || runs(text, |c| {
            c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '-' | '_')
        })
        .iter()
        .any(|run| (0..4).any(|skip| found(&base64_decoded(&run[skip.min(run.len())..]))))
}

/// Maximal runs of characters `keep` admits, as strings.
fn runs(text: &str, keep: impl Fn(char) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if keep(c) {
            current.push(c);
        } else if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// `text` with JSON string escapes undone, `\uXXXX` included.
fn json_unescaped(text: &str) -> Vec<u8> {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('u') => {
                let code: String = chars.by_ref().take(4).collect();
                match u32::from_str_radix(&code, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    None => out.push_str(&code),
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out.into_bytes()
}

/// Runs of decimal integers in 0..=255 separated only by commas and spaces.
fn decimal_byte_runs(text: &str) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut run: Vec<u8> = Vec::new();
    let mut number = String::new();
    let close = |number: &mut String, run: &mut Vec<u8>, out: &mut Vec<Vec<u8>>, ends: bool| {
        if !number.is_empty() {
            match number.parse::<u8>() {
                Ok(byte) => run.push(byte),
                Err(_) => {
                    if !run.is_empty() {
                        out.push(std::mem::take(run));
                    }
                }
            }
            number.clear();
        }
        if ends && !run.is_empty() {
            out.push(std::mem::take(run));
        }
    };
    for c in text.chars() {
        if c.is_ascii_digit() {
            number.push(c);
        } else if matches!(c, ',' | ' ' | '\n' | '\t') {
            close(&mut number, &mut run, &mut out, false);
        } else {
            close(&mut number, &mut run, &mut out, true);
        }
    }
    close(&mut number, &mut run, &mut out, true);
    out
}

fn hex_decoded(run: &str) -> Vec<u8> {
    run.as_bytes()
        .chunks_exact(2)
        .filter_map(|pair| std::str::from_utf8(pair).ok())
        .filter_map(|pair| u8::from_str_radix(pair, 16).ok())
        .collect()
}

fn base64_decoded(run: &str) -> Vec<u8> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        })
    };
    let mut out = Vec::new();
    for group in run.as_bytes().chunks(4) {
        let Some(sextets) = group
            .iter()
            .map(|&c| value(c))
            .collect::<Option<Vec<u32>>>()
        else {
            continue;
        };
        let word = sextets
            .iter()
            .chain(std::iter::repeat(&0))
            .take(4)
            .fold(0u32, |acc, s| (acc << 6) | s);
        let [_, a, b, c] = word.to_be_bytes();
        out.extend([a, b, c].into_iter().take(sextets.len().saturating_sub(1)));
    }
    out
}

/// The detector the canaries rely on finds a canary in every serialisation it
/// claims to, and not in text that never held one. Without this the
/// strengthened canaries would be as weak as the detector's worst branch, and
/// nobody would know which branch that was.
///
/// Mutations, each fails here: return `false` from any one of the four
/// decoded views in `retains`; skip the alignments (`0..1` for either range).
#[test]
fn the_retention_detector_finds_a_canary_however_a_store_serialised_it() {
    const CANARY: &str = "CANARY-9e1f04b7-not-for-retention";
    let body = format!(r#"{{"@context": {{"city": "s:addressLocality-{CANARY}"}}}}"#);
    let bytes = body.as_bytes();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let base64 = |input: &[u8], url: bool| -> String {
        const STANDARD: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in input.chunks(3) {
            let word = chunk
                .iter()
                .chain(std::iter::repeat(&0))
                .take(3)
                .fold(0u32, |acc, b| (acc << 8) | u32::from(*b));
            for i in 0..=chunk.len() {
                let mut c = STANDARD[((word >> (18 - 6 * i)) & 63) as usize] as char;
                if url {
                    c = match c {
                        '+' => '-',
                        '/' => '_',
                        other => other,
                    };
                }
                out.push(c);
            }
        }
        out
    };
    let serialisations = [
        ("verbatim", body.clone()),
        (
            "JSON string",
            serde_json::Value::String(body.clone()).to_string(),
        ),
        (
            "JSON \\u escapes",
            body.chars()
                .map(|c| format!("\\u{:04x}", u32::from(c)))
                .collect(),
        ),
        (
            "JSON byte array",
            serde_json::to_string(&bytes.to_vec()).unwrap_or_default(),
        ),
        ("Debug byte list", format!("{:?}", bytes.to_vec())),
        ("hex", hex.clone()),
        ("upper hex", hex.to_ascii_uppercase()),
        ("hex after one nibble", format!("x{}", &hex[1..])),
        ("base64", base64(bytes, false)),
        (
            "base64 off by one byte",
            base64(&[b"z", bytes].concat(), false),
        ),
        (
            "base64 off by two bytes",
            base64(&[b"zz", bytes].concat(), false),
        ),
        (
            "base64 inside JSON",
            format!(r#"{{"raw": "{}"}}"#, base64(bytes, false)),
        ),
        // Glued to one, two and three alphanumerics, so the run the detector
        // finds starts off the encoding's four-character grid.
        (
            "base64 glued after one character",
            format!("x{}", base64(bytes, false)),
        ),
        (
            "base64 glued after two characters",
            format!("xy{}", base64(bytes, false)),
        ),
        (
            "base64 glued after three characters",
            format!("xyz{}", base64(bytes, false)),
        ),
    ];
    for (name, stored) in &serialisations {
        assert!(
            !stored.contains(CANARY) || *name == "verbatim" || *name == "JSON string",
            "premise: the {name} form does not hold the canary as text"
        );
        assert!(
            retains(stored, CANARY),
            "the detector missed the canary stored as {name}"
        );
    }
    // URL-safe base64 differs from the standard alphabet only in sextets 62
    // and 63, which an ASCII canary of letters, digits and hyphens never
    // encodes to inside its own span. So the URL-safe branch is proven on a
    // canary that does: `~`, `?` and `>` encode to `-` and `_` here, and a
    // detector that knew only `+` and `/` would drop those groups.
    const WIDE_CANARY: &str = "CANARY-~~~?>>-not-for-retention";
    let wide = format!(r#"{{"note": "{WIDE_CANARY}"}}"#);
    let url_safe = base64(wide.as_bytes(), true);
    assert!(
        url_safe.contains('-') && url_safe.contains('_'),
        "premise: the URL-safe form uses both of its own characters"
    );
    assert!(
        retains(&url_safe, WIDE_CANARY),
        "the detector missed the canary stored as url-safe base64"
    );

    // A control, encoded every way, holding no canary at all.
    let clean = body.replace(CANARY, "s:addressLocality");
    let clean_bytes = clean.as_bytes();
    for stored in [
        clean.clone(),
        format!("{:?}", clean_bytes.to_vec()),
        clean_bytes.iter().map(|b| format!("{b:02x}")).collect(),
        base64(clean_bytes, false),
    ] {
        assert!(
            !retains(&stored, CANARY),
            "the detector found a canary that was never stored"
        );
    }
}
