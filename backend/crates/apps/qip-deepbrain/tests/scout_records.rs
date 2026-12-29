//! The deep brain's scout-bucket reader (R12-DATA-8014, decision 33.101,
//! ADR 0144 decision 4): a record the scout job wrote reaches the Source
//! Manifest Registry sink through `EvolutionEngine::keep_manifest`, objects
//! that do not describe themselves are absent and never registered, and no
//! other production path queues a manifest without the keep step.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// A test that returns `Result` so it can use `?` still has to assert, and the
// abort is the reporting mechanism rather than a defect.
#![allow(clippy::panic_in_result_fn)]

use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, ObjectId, Timestamp};
use qip_deepbrain::evolution::{EvolutionConfig, EvolutionEngine};
use qip_deepbrain::manifest_registry::{ManifestSink, Registration};
use qip_deepbrain::scout::{self, ScoutRecord};
use qip_deepbrain::scout_records::ScoutBucketRound;
use qip_financial::manifest::{ManifestV2, Refetch, SourceManifest};
use qip_market::quote::Tick;
use qip_market_ingestion::adapter::SensedRecord;
use qip_market_ingestion::synthetic::{EnvironmentConfig, SyntheticEnvironment};
use qip_storage::{BlobStore, MemoryBlobStore};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn at() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn tick() -> SensedRecord {
    SensedRecord::Tick(Tick {
        object_id: ObjectId::from_string("S"),
        venue: "TEST".to_string(),
        at: at(),
        capture_time: at(),
        sequence: None,
        price: Decimal::from_int(10),
        volume: Decimal::ZERO,
        quality: Default::default(),
    })
}

fn record(source: &str, body: &[u8]) -> Result<ScoutRecord> {
    let manifest = SourceManifest::from_hash(
        source,
        "/v1/rates",
        at(),
        body.len() as u64,
        qip_core::sha256_hex(body),
        ManifestV2::new(
            None,
            qip_contracts::governance::Entitlement::Granted {
                dataset: source.to_string(),
                usage: qip_contracts::governance::Usage::Research,
                expires_at: at().saturating_add(Duration::from_hours(1)),
            },
            None,
            at().saturating_add(Duration::from_hours(1)),
            "scout-test",
            "1",
            Refetch::Locator,
        )?,
    )?;
    ScoutRecord::new(source, manifest, vec![tick()])
}

fn engine() -> EvolutionEngine {
    let start = Timestamp::from_secs(1_796_000_000);
    let synthetic = EnvironmentConfig {
        seed: 7,
        step: Duration::from_mins(1),
        ..EnvironmentConfig::default()
    };
    EvolutionEngine::over_synthetic(
        EvolutionConfig::default(),
        SyntheticEnvironment::demo(start, synthetic),
        7,
        start,
    )
    .expect("the demo environment yields a reference universe")
}

/// A recording registry double: every manifest it is asked to register is
/// kept, and it answers `Written`.
#[derive(Debug, Default, Clone)]
struct Recording(Arc<Mutex<Vec<SourceManifest>>>);

impl Recording {
    fn manifests(&self) -> Vec<SourceManifest> {
        self.0.lock().unwrap().clone()
    }
}

impl ManifestSink for Recording {
    fn register(&self, manifest: &SourceManifest) -> Result<Registration> {
        self.0.lock().unwrap().push(manifest.clone());
        Ok(Registration::Written)
    }
}

/// A fixture bucket with one valid scout record reaches the registry sink
/// through the engine's keep step, and the bounded queue holds it too.
///
/// Mutation: replace the `Self::keep_manifest` call in
/// `EvolutionEngine::keep_scout_bucket` with a direct `push_back` — the sink
/// records nothing and the first equality fails. Mutation: delete
/// `sink.register` in `keep_manifest` — the sink records nothing and fails too.
#[test]
fn a_scout_record_reaches_the_registry_sink() -> Result<()> {
    let store = MemoryBlobStore::new();
    let first = record("rates", b"body-1")?;
    assert!(
        scout::write_scout_record(&store, &first)?,
        "premise: the scout wrote the record"
    );
    let sink = Recording::default();
    let mut engine = engine().with_manifest_sink(Arc::new(sink.clone()));
    let round = engine.absorb_scout_bucket(&store)?;
    assert_eq!(
        round,
        ScoutBucketRound {
            kept: 1,
            rejected: 0
        }
    );
    assert_eq!(
        sink.manifests(),
        vec![first.manifest().clone()],
        "the registry sink did not receive the record's manifest"
    );
    assert_eq!(
        engine.document_manifests().count(),
        1,
        "the bounded queue did not hold the manifest as well"
    );
    Ok(())
}

/// An object that does not describe itself is absent and never registered,
/// while the one honest record beside it still reaches the sink.
///
/// Mutation: delete the `record.key() != key` comparison in
/// `scout::decode_valid_object` — the misfiled object validates and is
/// registered, so the `rejected` and `kept` assertions fail.
#[test]
fn an_object_that_does_not_validate_is_absent_and_never_registered() -> Result<()> {
    let store = MemoryBlobStore::new();
    let good = record("rates", b"body-1")?;
    scout::write_scout_record(&store, &good)?;
    store.put(
        "rates/not-the-hash.json",
        serde_json::to_vec(&good).map_err(|e| Error::invalid(e.to_string()))?,
    )?;
    store.put("elsewhere/garbage.json", b"not json".to_vec())?;
    assert_eq!(store.list("")?.len(), 3, "premise: three objects");
    let sink = Recording::default();
    let mut engine = engine().with_manifest_sink(Arc::new(sink.clone()));
    let round = engine.absorb_scout_bucket(&store)?;
    assert_eq!(
        round,
        ScoutBucketRound {
            kept: 1,
            rejected: 2
        }
    );
    assert_eq!(
        sink.manifests(),
        vec![good.manifest().clone()],
        "a record that did not validate reached the registry"
    );
    Ok(())
}

/// A registry that cannot take a manifest stops the read and leaves the queue
/// without it (the Knowledge Persistence Invariant).
#[test]
fn a_registry_that_refuses_a_manifest_stops_the_read_and_queues_nothing() -> Result<()> {
    #[derive(Debug)]
    struct Down;
    impl ManifestSink for Down {
        fn register(&self, _: &SourceManifest) -> Result<Registration> {
            Err(Error::unavailable("spanner is unreachable"))
        }
    }
    let store = MemoryBlobStore::new();
    let first = record("rates", b"body-1")?;
    scout::write_scout_record(&store, &first)?;
    let mut engine = engine().with_manifest_sink(Arc::new(Down));
    let refused = engine.absorb_scout_bucket(&store);
    assert!(refused.is_err());
    assert_eq!(
        engine.document_manifests().count(),
        0,
        "an unpersisted manifest was queued"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The source scan: no other path queues a manifest without keep_manifest
// ---------------------------------------------------------------------------

/// Production source with comments removed. String literals and character
/// literals are kept so a `//` inside one does not look like a comment.
fn without_comments(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = String::with_capacity(source.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i..].starts_with(b"/*") {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
        } else if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            out.push(quote as char);
            i += 1;
            while i < bytes.len() {
                let c = bytes[i];
                out.push(c as char);
                i += 1;
                if c == b'\\' && i < bytes.len() {
                    out.push(bytes[i] as char);
                    i += 1;
                } else if c == quote {
                    break;
                }
            }
        } else {
            let c = source[i..].chars().next().expect("a character");
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

fn is_identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Findings for a piece of stripped production source: every identifier-bound
/// mention of `document_manifests` must be the field declaration, its
/// constructor initializer, the reader method, or the `&mut self.document_manifests`
/// argument handed to `keep_manifest`. Any binding of an alias to the queue is
/// a finding, so a later `push_back` through the alias cannot hide behind a
/// name the scan does not know.
fn document_manifests_findings(stripped: &str) -> Vec<String> {
    let mut findings = Vec::new();
    for (index, _) in stripped.match_indices("document_manifests") {
        let before = stripped[..index].chars().next_back();
        let after = stripped[index + "document_manifests".len()..]
            .chars()
            .next();
        if before.is_some_and(is_identifier_char) || after.is_some_and(is_identifier_char) {
            continue;
        }
        let line_start = stripped[..index].rfind('\n').map_or(0, |n| n + 1);
        let line_end = stripped[index..]
            .find('\n')
            .map_or(stripped.len(), |n| index + n);
        let line = stripped[line_start..line_end].trim();
        let statement_start = stripped[..index]
            .rfind([';', '{', '}'])
            .map_or(0, |n| n + 1);
        let statement = &stripped[statement_start..index];
        let allowed = line.contains("document_manifests: std::collections::VecDeque")
            || line.contains("fn document_manifests(")
            || line.contains("self.document_manifests.iter()")
            || (line.contains("&mut self.document_manifests")
                && statement.contains("keep_manifest("));
        if !allowed {
            findings.push(format!(
                "line `{line}` touches document_manifests outside keep_manifest"
            ));
        }
    }
    // An alias binding: `let q = &mut self.document_manifests;` or
    // `let q = self.document_manifests;`.
    for (index, _) in stripped.match_indices("let ") {
        let line_end = stripped[index..]
            .find('\n')
            .map_or(stripped.len(), |n| index + n);
        let line = &stripped[index..line_end];
        let mentions_queue = line.match_indices("document_manifests").any(|(at, _)| {
            let before = line[..at].chars().next_back();
            let after = line[at + "document_manifests".len()..].chars().next();
            !before.is_some_and(is_identifier_char) && !after.is_some_and(is_identifier_char)
        });
        if mentions_queue && !line.contains("self.document_manifests.iter()") && line.contains('=')
        {
            findings.push(format!(
                "an alias binds document_manifests: `{}`",
                line.trim()
            ));
        }
    }
    findings
}

fn production_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            production_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// No production source puts a manifest in `document_manifests` except through
/// `EvolutionEngine::keep_manifest`; the scan detects a direct second push
/// site and an alias binding, and the production source passes it.
///
/// Mutation: add `self.document_manifests.push_back(manifest);` or
/// `let q = &mut self.document_manifests;` in a production source — the scan
/// names it.
#[test]
fn no_other_path_puts_a_manifest_in_document_manifests_without_keep_manifest() {
    let kept = concat!(
        "pub struct EvolutionEngine {\n",
        "    document_manifests: std::collections::VecDeque<SourceManifest>,\n",
        "}\n",
        "impl EvolutionEngine {\n",
        "    fn new() -> Self { Self { document_manifests: std::collections::VecDeque::new() } }\n",
        "    pub fn document_manifests(&self) -> impl Iterator<Item = &SourceManifest> {\n",
        "        self.document_manifests.iter()\n",
        "    }\n",
        "    fn accepted(&mut self, manifest: SourceManifest) -> Result<()> {\n",
        "        Self::keep_manifest(\n",
        "            &mut self.document_manifests,\n",
        "            None,\n",
        "            &mut 0,\n",
        "            manifest,\n",
        "        )\n",
        "    }\n",
        "    pub(crate) fn keep_manifest(\n",
        "        queue: &mut std::collections::VecDeque<SourceManifest>,\n",
        "        _sink: Option<&dyn ManifestSink>,\n",
        "        _revisions: &mut u64,\n",
        "        manifest: SourceManifest,\n",
        "    ) -> Result<()> {\n",
        "        queue.push_back(manifest);\n",
        "        Ok(())\n",
        "    }\n",
        "}\n",
    );
    assert!(
        document_manifests_findings(kept).is_empty(),
        "premise: the keep path is allowed: {:?}",
        document_manifests_findings(kept)
    );
    let direct = kept.replace(
        "queue.push_back(manifest);",
        "self.document_manifests.push_back(manifest);",
    );
    assert!(
        !document_manifests_findings(&direct).is_empty(),
        "a direct second push site was not found"
    );
    let alias = kept.replace(
        "queue.push_back(manifest);",
        "let q = &mut self.document_manifests;\n        q.push_back(manifest);",
    );
    assert!(
        !document_manifests_findings(&alias).is_empty(),
        "an alias binding to the queue was not found"
    );

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sources = Vec::new();
    production_sources(&root, &mut sources);
    let mut seen = 0usize;
    let mut findings = Vec::new();
    for path in &sources {
        let text = std::fs::read_to_string(path).expect("production source is readable");
        let stripped = without_comments(&text);
        seen += stripped.matches("document_manifests").count();
        for finding in document_manifests_findings(&stripped) {
            findings.push(format!("{}: {finding}", path.display()));
        }
    }
    assert!(
        seen >= 4,
        "only {seen} mentions of document_manifests were found; the scan is reading nothing"
    );
    assert!(findings.is_empty(), "{findings:#?}");
}
