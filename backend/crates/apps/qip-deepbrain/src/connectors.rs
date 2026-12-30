//! A catalogued connector, polled by the research node beside its own
//! stream, under a licensing gate that is re-asked before every poll.
//!
//! The fast brain has had this arm since ADR 0034 (`qip_fastbrain::feed::Feed::Connector`);
//! the deep brain did not, and ADR 0057's replay-under-admission was the
//! only way its ledger could hold a reference from a real vendor. The
//! review found that a replay's bytes are not a vendor's — a hand-written
//! file headed with a connector's name conferred that connector's standing
//! on whatever it held — so replayed bytes now count for no vendor, and this
//! arm is what lets the ledger hold a vendor's standing honestly: a fetch
//! this process made, from the vendor, digested where the bytes existed.
//!
//! # Additive, not a replacement
//!
//! The fast brain's connector *replaces* its synthetic exchange. Here the
//! arms are polled *beside* the engine's own stream, because the learning
//! desk fits on bars and no shipped connector emits one — the Coinbase
//! ticker ships ticks, the ECB rates ship macro observations, and Alpaca's
//! bars are refused by the catalogue until its terms are read. A deep brain
//! whose only stream was a tick connector would fit nothing and search
//! nothing. So the own stream (synthetic, replay or tape) keeps feeding the
//! desk, and each arm feeds the platform's observations and its reference
//! ledger, which is what rule 31 counts.
//!
//! # ADR 0024, and which brain can dial a vendor
//!
//! The deep brain carries the egress sidecar (`catalogue.tf`,
//! `egress_proxy = true`) and the fast brain deliberately does not (ADR
//! 0008: port 9102 on the proxy is a route to a language model). So the arm
//! the fast brain has always had is one it cannot use — `manifest_wiring.rs`
//! says so in its credential-mount rule — and this arm is the first on a
//! workload that can actually reach the vendor its manifest names. The
//! proxy's bootstrap names one of the two admitted connectors' hosts today
//! (`api.frankfurter.dev`, the `frankfurter` listener); Coinbase's is
//! deliberately absent, and selecting it is an edit to
//! `infrastructure/egress/envoy.yaml` reviewed with the tfvars that name it.
//!
//! # What a lapsed licence does
//!
//! The gate is re-asked at the instant of every poll, before the socket. A
//! refusal withdraws the source from the platform — its references stop
//! counting as live backing that instant — and is returned as the poll's
//! error, which stops the node loop, exactly as it stops the fast brain's:
//! an empty batch and a source this platform is no longer licensed to read
//! are indistinguishable downstream, and the second must stop the node
//! rather than quietly starve it. The replay-under-admission path takes the
//! other posture (a refused *round*, on the round line) because a replay is
//! a file this repository owns; a vendor is not.

use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_core::kv::KeyValueStore;
use qip_data_finder::admission::{
    AdmittedSource, CatalogueEntry, LicensingDecision, StandingAdmission,
};
use qip_data_finder::reference::{DataPeriod, DataReference, RevisionCheck, SourceOrigin};
use qip_data_finder::refetch::{ReFetchDriver, ReFetchFinding, TransportRefetcher};
use qip_data_finder::registration::RegistrationRegistry;
use qip_kernel::Platform;
use qip_kernel::evidence_intake::{EvidenceIntake, WithheldRecord};
use qip_market_ingestion::adapter::{DataAdapter, SensedRecord};
use qip_market_ingestion::connector::SourceConnector;
use qip_market_ingestion::connector::journal::StreamLedger;
use qip_market_ingestion::connector::manifest::SourceManifest;
use qip_market_ingestion::connector::transport::SourceTransport;
use qip_market_ingestion::connector_feed::ConnectorFeed;
use qip_storage::BlobStore;
use qip_storage::tick_capture::{RetentionRight, TickLakeWriter};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The variable naming what the tick lake may keep per licensing class, as
/// `class=canonical`, comma-separated — for example
/// `public=canonical,internal=canonical`. Unset, no arm captures.
///
/// `canonical+raw` is refused and stops the process (ADR 0416): every arm
/// here is a connector, a connector's payload is external content that is
/// discarded once extracted (R12-DATA-2014), and `captured_of` hands the lake
/// the payload's hash and never its bytes. A raw right granted here could
/// therefore keep nothing, and accepting it would let an operator believe raw
/// bytes were retained when they were not.
///
/// Read here and not defaulted: a retention right is a reading of a vendor's
/// terms, and a right nobody evaluated is not a right. A class the variable
/// does not name is refused by the writer at capture, counted on the feed's
/// `tick_lake_failures`, and never written under a default.
pub const TICK_LAKE_RETENTION_VARIABLE: &str = "QIP_DEEPBRAIN_TICK_LAKE_RETENTION";

/// Events per partition before a segment is sealed, and in total before
/// every partition is. Bounded so a burst cannot hold memory the process
/// does not have.
pub const TICK_LAKE_BATCH: usize = 512;
pub const TICK_LAKE_MAX_BUFFERED: usize = 4_096;

/// The licensing classes a retention policy may name: the strings the feed
/// files a capture under (`format!("{:?}", licensing).to_ascii_lowercase()`).
const LICENSING_CLASSES: [&str; 5] = ["public", "internal", "licensed", "restricted", "synthetic"];

/// The tick lake each connector arm seals its released ticks, quotes and
/// trades into (R12-TICK-2042, R12-DATA-2004), when the operator has said
/// what may be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TickLakeSettings {
    pub retention: BTreeMap<String, RetentionRight>,
    /// Rights read per venue, from `venue/<name>=canonical|none` entries
    /// (R12-DATA-1039). A venue's own entry decides for its events; a venue
    /// with none falls back to its licensing class.
    pub venues: BTreeMap<String, RetentionRight>,
}

impl TickLakeSettings {
    /// `None` when the variable is unset. Refuses a blank list, an unknown
    /// class, a class named twice, `canonical+raw` (ADR 0416: a connector's
    /// payload never reaches the raw slot), and any right other than
    /// `canonical` — raw bytes kept without the canonical record would be a
    /// lake nothing can replay, and `none` is said by leaving the class out.
    pub fn from_lookup(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Option<Self>> {
        let Some(raw) = lookup(TICK_LAKE_RETENTION_VARIABLE) else {
            return Ok(None);
        };
        let mut retention = BTreeMap::new();
        let mut venues = BTreeMap::new();
        for entry in raw.split(',').map(str::trim) {
            let Some((class, right)) = entry.split_once('=') else {
                return Err(Error::invalid(format!(
                    "{TICK_LAKE_RETENTION_VARIABLE} entry `{entry}` is not `class=right`; name a \
                     licensing class and `canonical`"
                )));
            };
            if let Some(venue) = class.trim().strip_prefix("venue/") {
                let right = match right.trim() {
                    "canonical" => RetentionRight {
                        canonical: true,
                        raw: false,
                    },
                    "none" => RetentionRight {
                        canonical: false,
                        raw: false,
                    },
                    other => {
                        return Err(Error::invalid(format!(
                            "{TICK_LAKE_RETENTION_VARIABLE} gives venue `{venue}` the right \
                             `{other}`; a venue is `canonical` or `none` (a connector's raw \
                             bytes are never kept, ADR 0416)"
                        )));
                    }
                };
                if venue.is_empty() || venues.insert(venue.to_string(), right).is_some() {
                    return Err(Error::invalid(format!(
                        "{TICK_LAKE_RETENTION_VARIABLE} names venue `{venue}` empty or twice; \
                         one venue has one reading of its terms"
                    )));
                }
                continue;
            }
            let class = class.trim().to_ascii_lowercase();
            if !LICENSING_CLASSES.contains(&class.as_str()) {
                return Err(Error::invalid(format!(
                    "{TICK_LAKE_RETENTION_VARIABLE} names `{class}`, which is not a licensing \
                     class; use one of {LICENSING_CLASSES:?}"
                )));
            }
            let right = match right.trim() {
                "canonical" => RetentionRight {
                    canonical: true,
                    raw: false,
                },
                "canonical+raw" => {
                    return Err(Error::invalid(format!(
                        "{TICK_LAKE_RETENTION_VARIABLE} gives `{class}` the right \
                         `canonical+raw`, which a connector arm cannot use: a connector's \
                         payload is external content and the lake keeps its hash, never its \
                         bytes (ADR 0416, R12-DATA-2014); grant `canonical`"
                    )));
                }
                other => {
                    return Err(Error::invalid(format!(
                        "{TICK_LAKE_RETENTION_VARIABLE} gives `{class}` the right `{other}`; \
                         only `canonical` exists for a connector arm, and a class that may keep \
                         nothing is left out of the list"
                    )));
                }
            };
            if retention.insert(class.clone(), right).is_some() {
                return Err(Error::invalid(format!(
                    "{TICK_LAKE_RETENTION_VARIABLE} names `{class}` twice; one class has one \
                     reading of its terms"
                )));
            }
        }
        Ok(Some(Self { retention, venues }))
    }

    /// One writer over `store`, for one arm.
    pub fn writer(&self, store: Arc<dyn BlobStore>) -> Result<TickLakeWriter> {
        Ok(TickLakeWriter::new(
            store,
            self.retention.clone(),
            TICK_LAKE_BATCH,
            TICK_LAKE_MAX_BUFFERED,
        )?
        .with_venue_rights(self.venues.clone()))
    }
}

/// The variable that turns on the durable knowledge-pack store
/// (R12-DATA-1041): `store` keeps every pack a connector poll produces under
/// [`KNOWLEDGE_PACK_NAMESPACE`]; `off`, or unset, keeps none. Anything else
/// stops the process.
pub const KNOWLEDGE_PACKS_VARIABLE: &str = "QIP_DEEPBRAIN_KNOWLEDGE_PACKS";

/// The blob namespace knowledge packs are kept under.
pub const KNOWLEDGE_PACK_NAMESPACE: &str = qip_storage::classes::KNOWLEDGE_PACK_NAMESPACE;

/// Whether this node keeps knowledge packs. `false` when unset.
pub fn knowledge_packs_enabled(lookup: &dyn Fn(&str) -> Option<String>) -> Result<bool> {
    match lookup(KNOWLEDGE_PACKS_VARIABLE).as_deref().map(str::trim) {
        None | Some("off") => Ok(false),
        Some("store") => Ok(true),
        Some(other) => Err(Error::invalid(format!(
            "{KNOWLEDGE_PACKS_VARIABLE} is `{other}`; it is `store` or `off`"
        ))),
    }
}

/// What an arm's knowledge-pack store has done, for the banner and for a
/// test that asserts the store ran rather than assuming it did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackStoreStats {
    /// Packs written.
    pub written: u64,
    /// Encoded bytes of the packs written, and of the bodies they were
    /// derived from: the durable layer's size beside the source's.
    pub pack_bytes: u64,
    pub source_bytes: u64,
    /// Packs refused because they were not smaller than their source, or
    /// could not be measured. Refused rather than kept: the durable layer
    /// is a compact interpretation, and a pack as large as the body it came
    /// from is a copy wearing a schema.
    pub refused_not_smaller: u64,
    /// Writes the store failed, and the last reason.
    pub failures: u64,
    pub last_failure: Option<String>,
}

/// The variable naming how often, in research cycles, each connector arm
/// asks its source for the extents the platform referenced from it again
/// (R12-DATA-1037). Unset or `0` disables the pass.
pub const REFETCH_EVERY_VARIABLE: &str = "QIP_DEEPBRAIN_REFETCH_EVERY";

/// Extents one arm re-fetches per pass, so a pass is a bounded cost against
/// the vendor's quota rather than a re-download of the whole ledger.
pub const REFETCH_BUDGET: usize = 16;

/// The re-fetch cadence in cycles; `0` when unset. Refuses anything that is
/// not a cycle count.
pub fn refetch_every(lookup: &dyn Fn(&str) -> Option<String>) -> Result<u64> {
    match lookup(REFETCH_EVERY_VARIABLE) {
        None => Ok(0),
        Some(raw) => raw.trim().parse().map_err(|_| {
            Error::invalid(format!(
                "{REFETCH_EVERY_VARIABLE} is {raw:?}, not a cycle count; 0 disables the re-fetch \
                 pass"
            ))
        }),
    }
}

/// The usage a fetch manifest grants, taken from the gate's decision.
///
/// Not a constant: a manifest naming a usage the licence did not grant would
/// be a right nobody granted (R12-DATA-8013, owner decision 2026-11-29). The
/// decision records the usages the licence permits at the admitted instant,
/// and the first is what the manifest states. A decision with no usage cannot
/// state one and is refused before any fetch is made.
fn manifest_usage(decision: &LicensingDecision) -> Result<qip_contracts::governance::Usage> {
    decision.usages.first().copied().ok_or_else(|| {
        Error::denied(format!(
            "the licensing decision for `{}` records no usage, so no fetch manifest can state one",
            decision.source_id
        ))
    })
}

/// The footprint of a pack worth keeping: measured, and smaller than the
/// body it was derived from.
fn keepable(footprint: Option<(u64, u64)>) -> Option<(u64, u64)> {
    footprint.filter(|(pack_bytes, source_bytes)| pack_bytes < source_bytes)
}

/// One catalogued connector, its standing gate, and the admission the
/// platform's reference ledger names the licence by.
#[derive(Debug)]
pub struct ConnectorArm {
    feed: ConnectorFeed,
    admission: StandingAdmission,
    /// The gate's latest decision bound to the manifest — what
    /// `Platform::admit_source` is handed before every poll.
    admitted: AdmittedSource,
    /// What the last poll's evidence did to the world fabric.
    last_evidence: EvidenceIntake,
    /// Records the last poll released that the world fabric withheld from
    /// observation (R12-EVID-1200), each named by its claim with the
    /// fabric's reason.
    last_withheld: Vec<WithheldRecord>,
    /// Where this arm keeps its knowledge packs, when the root opened a
    /// store for them (R12-DATA-1041).
    pack_store: Option<Arc<dyn BlobStore>>,
    pack_stats: PackStoreStats,
    /// What re-fetching this source's extents has found, across passes.
    refetch: ReFetchDriver,
}

impl ConnectorArm {
    /// Open a catalogued source through the egress proxy at `base_url`.
    ///
    /// The gate runs first, before any socket is touched, against the
    /// registry the node's configuration stands for; a source the catalogue
    /// refuses never has a transport built for it.
    pub fn open(
        source_id: &str,
        base_url: &str,
        registrations: &RegistrationRegistry,
        seed: u64,
        at: Timestamp,
    ) -> Result<Self> {
        let class = qip_market_ingestion::connector_feed::shipped_class(source_id)?;
        let (admission, decision) =
            StandingAdmission::open(registrations.clone(), source_id, class, at)?;
        // Every fetch this arm's platform accepts leaves a version-2 manifest
        // (R12-DATA-8013), collected by `drain_document_manifests`.
        let usage = manifest_usage(&decision)?;
        let mut feed = ConnectorFeed::open(source_id, base_url, seed, at)?
            .with_document_manifests(source_id, usage);
        // `feed.manifest()` is borrowed by `from_decision`'s error path too,
        // so the failure is matched rather than `?`-propagated: a refusal
        // here leaves the socket `ConnectorFeed::open` already holds with no
        // other path back to this function's stack frame, and until
        // 2026-09-12 that socket was released only by `Drop`, silently,
        // rather than by `ConnectorFeed::shutdown` — the same release every
        // exit past this constructor uses (`with_release` in `main.rs`).
        // Inert today (every shipped `SourceConnector::shutdown` is the
        // trait's no-op default), but the admission gate is exactly the
        // check a lapsed or misdeclared licence trips, so this is the one
        // failure arm most likely to be exercised in practice.
        //
        // The `shutdown` call's own result was discarded here until
        // 2026-09-13 (`let _ = feed.shutdown(at);`): a real release failure
        // on top of an admission refusal vanished silently, leaving an
        // operator who saw only the refusal with no way to know the socket
        // was also still open. `Error::and_release` folds it in instead,
        // keeping the admission refusal's class.
        match AdmittedSource::from_decision(&decision, feed.manifest()) {
            Ok(admitted) => Ok(Self {
                feed,
                admission,
                admitted,
                last_evidence: EvidenceIntake::default(),
                last_withheld: Vec::new(),
                pack_store: None,
                pack_stats: PackStoreStats::default(),
                refetch: ReFetchDriver::new(),
            }),
            Err(error) => Err(error.and_release(feed.shutdown(at))),
        }
    }

    /// The same assembly over a caller-supplied transport, through the real
    /// catalogue: how a test drives the arm against the recorded emulator
    /// with no socket, through the identical runtime path a deployment
    /// takes.
    pub fn over_transport(
        connector: Box<dyn SourceConnector + Send>,
        manifest: SourceManifest,
        transport: Box<dyn SourceTransport + Send>,
        registrations: &RegistrationRegistry,
        seed: u64,
        at: Timestamp,
    ) -> Result<Self> {
        let entries = qip_data_finder::admission::catalogue()?;
        Self::over_transport_admitted_by(
            &entries,
            connector,
            manifest,
            transport,
            registrations,
            seed,
            at,
        )
    }

    /// The same, against a caller-supplied catalogue — for the one arm
    /// worth testing that the real catalogue cannot produce: a licence that
    /// lapses between two polls, since no shipped entry expires and putting
    /// an expiry into a real vendor's evaluation to satisfy a test is the
    /// opposite of what that file is for.
    #[allow(clippy::too_many_arguments)]
    pub fn over_transport_admitted_by(
        entries: &[CatalogueEntry],
        connector: Box<dyn SourceConnector + Send>,
        manifest: SourceManifest,
        transport: Box<dyn SourceTransport + Send>,
        registrations: &RegistrationRegistry,
        seed: u64,
        at: Timestamp,
    ) -> Result<Self> {
        let (admission, decision) = StandingAdmission::over(
            entries.to_vec(),
            registrations.clone(),
            &manifest.source_id,
            manifest.licensing,
            at,
        )?;
        let manifest_source_id = manifest.source_id.clone();
        let usage = manifest_usage(&decision)?;
        let mut feed = ConnectorFeed::over_transport(connector, manifest, transport, seed, at)?
            .with_document_manifests(manifest_source_id, usage);
        // Released on the way out, same as `Self::open` above: a refusal
        // here has no other path back to this stack frame, and unlike
        // `Self::open` the transport this constructor is handed is the one
        // this crate's own tests use to pin the invariant, so a leak here
        // was the one this arm's admission-refusal test could actually
        // catch. The same fold as `Self::open`'s: a shutdown failure on top
        // of the admission refusal is appended rather than discarded.
        let admitted = match AdmittedSource::from_decision(&decision, feed.manifest()) {
            Ok(admitted) => admitted,
            Err(error) => return Err(error.and_release(feed.shutdown(at))),
        };
        Ok(Self {
            feed,
            admission,
            admitted,
            last_evidence: EvidenceIntake::default(),
            last_withheld: Vec::new(),
            pack_store: None,
            pack_stats: PackStoreStats::default(),
            refetch: ReFetchDriver::new(),
        })
    }

    /// Seal what this arm releases into the tick lake `writer` holds.
    pub fn with_tick_lake(mut self, writer: TickLakeWriter) -> Self {
        self.feed = self.feed.with_tick_lake(writer);
        self
    }

    /// Keep every knowledge pack this arm's polls produce on `store`.
    ///
    /// The store is wrapped in the pack class's write check (R12-DATA-1041),
    /// so whatever the caller hands in, bytes that are not a compact pack in
    /// the packs namespace are refused before they reach it.
    pub fn with_knowledge_packs(mut self, store: Arc<dyn BlobStore>) -> Self {
        let class = qip_storage::classes::blob_class(
            qip_storage::classes::DECLARED,
            KNOWLEDGE_PACK_NAMESPACE,
        )
        .copied();
        self.pack_store = Some(match class {
            Ok(class) => Arc::new(qip_storage::class_checked::ClassCheckedStore::new(
                store, class,
            )),
            // An undeclared class is a build defect; keep the caller's store
            // rather than none so the pack write is not silently dropped.
            Err(_) => store,
        });
        self
    }

    /// What the knowledge-pack store has done.
    pub const fn knowledge_packs(&self) -> &PackStoreStats {
        &self.pack_stats
    }

    /// Write the packs the feed holds, keyed by source and content hash so a
    /// re-run writes the same key rather than a second copy. A failed write
    /// does not fail the poll — the records are committed and the loop is
    /// owed them — but it is counted with its reason, as the tick lake's is.
    fn persist_packs(&mut self) {
        let packs = self.feed.drain_knowledge_packs();
        let Some(store) = &self.pack_store else {
            return;
        };
        for (pack, footprint) in packs {
            let Some((pack_bytes, source_bytes)) = keepable(footprint) else {
                self.pack_stats.refused_not_smaller =
                    self.pack_stats.refused_not_smaller.saturating_add(1);
                continue;
            };
            let written = pack.encode().and_then(|bytes| {
                let key = format!(
                    "{}/{}-{}.json",
                    self.admitted.source_id(),
                    pack.created_ms,
                    qip_core::hash::sha256_hex(&bytes)
                );
                store.put(&key, bytes)
            });
            match written {
                Ok(()) => {
                    self.pack_stats.written = self.pack_stats.written.saturating_add(1);
                    self.pack_stats.pack_bytes =
                        self.pack_stats.pack_bytes.saturating_add(pack_bytes);
                    self.pack_stats.source_bytes =
                        self.pack_stats.source_bytes.saturating_add(source_bytes);
                }
                Err(error) => {
                    self.pack_stats.failures = self.pack_stats.failures.saturating_add(1);
                    self.pack_stats.last_failure = Some(error.message().to_string());
                }
            }
        }
    }

    /// Captures the lake refused or failed, and the last reason.
    pub fn tick_lake_failures(&self) -> (u64, Option<&str>) {
        self.feed.tick_lake_failures()
    }

    /// What the last poll's checked evidence did to the world fabric.
    pub const fn last_evidence(&self) -> &EvidenceIntake {
        &self.last_evidence
    }

    /// Records the last poll released that the world fabric withheld, each
    /// named by its claim with the fabric's reason.
    pub fn last_withheld(&self) -> &[WithheldRecord] {
        &self.last_withheld
    }

    pub fn source_id(&self) -> &str {
        self.admitted.source_id()
    }

    /// The version-2 manifests of the fetches the platform accepted since the
    /// last call (R12-DATA-8013).
    pub fn drain_document_manifests(&mut self) -> Vec<qip_financial::manifest::SourceManifest> {
        self.feed.drain_document_manifests()
    }

    pub fn admitted(&self) -> &AdmittedSource {
        &self.admitted
    }

    /// Keep this stream's record on `store`, resuming the last process's
    /// position; see `ConnectorFeed::journal_to` for why this must precede
    /// the first poll and what a zero means.
    pub fn journal_to(&mut self, store: Arc<dyn KeyValueStore>) -> Result<usize> {
        self.feed.journal_to(store)
    }

    pub fn ledger(&self) -> Option<&StreamLedger> {
        self.feed.ledger()
    }

    /// The gate's and the admission's own account of themselves, for the
    /// banner — the check count is what distinguishes a gate consulted on
    /// every poll from one consulted at start-up.
    pub fn describe(&self) -> String {
        format!(
            "{}; {}",
            self.admission.describe(),
            self.admitted.describe()
        )
    }

    /// Ask the gate at `until`, copy its answer into the platform, and poll
    /// with the fetch referenced on the platform's ledger between the poll
    /// and the checkpoint commit. A refusal by the gate withdraws the source
    /// from the platform and is the poll's error; a refusal by the platform
    /// to reference the fetch unwinds the connector so the next poll
    /// re-fetches (`ConnectorFeed::poll_referencing`).
    ///
    /// The poll's checked evidence is then forwarded into the world model's
    /// fabric (`Platform::absorb_evidence`, R12-EVID-2031..2039), after the
    /// records were committed and before they are handed up — so the fabric
    /// the poisoning detector reads holds every claim this arm released,
    /// beside every other arm's, and a disagreement between two vendors is a
    /// contest there rather than two private fabrics each agreeing with
    /// itself. Until this call the feed held its evidence, bounded, until it
    /// dropped the oldest: `drain_evidence` had no caller in any binary.
    pub fn poll(&mut self, platform: &mut Platform, until: Timestamp) -> Result<Vec<SensedRecord>> {
        // Before the gate and the request: a source that asked not to be
        // read is not contacted to find that out again.
        platform.refuse_removed_source(self.admitted.source_id())?;
        match self
            .admission
            .check(until)
            .and_then(|decision| AdmittedSource::from_decision(&decision, self.feed.manifest()))
        {
            Ok(admitted) => {
                self.admitted = admitted.clone();
                if platform.admitted_source(admitted.source_id()) != Some(&admitted) {
                    platform.admit_source(admitted);
                }
            }
            Err(refusal) => {
                platform.withdraw_source(self.admitted.source_id());
                return Err(refusal);
            }
        }
        let identified = self
            .feed
            .poll_referencing_identified(until, &mut |digest| {
                platform.reference_fetch(digest, until).map(|_| ())
            })?;
        // A record is handed up for observation only if the world fabric
        // stood behind its claim (R12-EVID-1200): the connector's own check
        // ran against one source's private fabric, the world's against all.
        let released = platform.admit_world_records(
            self.feed.drain_evidence(),
            identified
                .into_iter()
                .map(|(record, claim)| (record, Some(claim)))
                .collect(),
            until,
        );
        self.last_evidence = released.intake;
        self.last_withheld = released.withheld;
        let records = released.records;
        self.persist_packs();
        Ok(records)
    }

    /// Poll once for the scout job (ADR 0144, R12-DATA-8112): the same
    /// licence gate as [`Self::poll`], and the same transport, but no
    /// platform — the scout holds none, and so can reference nothing on a
    /// trading ledger. The fetch is handed over as a [`crate::scout::ScoutRecord`]
    /// (its version-2 manifest beside what it decoded), or `None` when the
    /// poll yielded no records. A refused gate is the poll's error.
    pub fn scout_poll(&mut self, until: Timestamp) -> Result<Option<crate::scout::ScoutRecord>> {
        self.admission
            .check(until)
            .and_then(|decision| AdmittedSource::from_decision(&decision, self.feed.manifest()))?;
        let identified = self
            .feed
            .poll_referencing_identified(until, &mut |_| Ok(()))?;
        // The evidence this poll checked is the trading plane's input and
        // the scout has no fabric to put it in; it is discarded here rather
        // than left to accumulate to the feed's bound.
        drop(self.feed.drain_evidence());
        let manifests = self.feed.drain_document_manifests();
        let (Some(manifest), false) = (manifests.into_iter().last(), identified.is_empty()) else {
            return Ok(None);
        };
        let records = identified.into_iter().map(|(record, _)| record).collect();
        crate::scout::ScoutRecord::new(self.admitted.source_id(), manifest, records).map(Some)
    }

    /// Ask the source again, through this arm's own transport, for up to
    /// `budget` of the extents the platform's ledger holds from it, and mark
    /// on the ledger every one the source no longer serves (R12-DATA-1037).
    ///
    /// The licence is asked first, as a poll asks it: a source this platform
    /// may no longer read is not contacted to verify what it once served, and
    /// the refusal withdraws it and is returned. An unchanged extent is
    /// reported only. A revised one is recorded at once, through
    /// `Platform::record_reference`'s revision branch, as a reference of its
    /// own: left to the next poll, a revision sat unflagged on the ledger, the
    /// log and the metric until that poll happened to cover the same extent.
    pub fn refetch(
        &mut self,
        platform: &mut Platform,
        budget: usize,
        at: Timestamp,
    ) -> Result<Vec<ReFetchFinding>> {
        self.refetch_matching(platform, budget, at, |_| true)
    }

    /// Ask the source again for the extents a replay of a past document
    /// touches (R12-DATA-8018): the references from this source whose period
    /// overlaps `period` and which name at least one of `subjects`. The
    /// served bytes are hashed and compared with the reference's hash, never
    /// stored, so a replay reads the world as the provider serves it now and
    /// says whether that differs from what was first read, instead of
    /// reading a copy. Not on a cadence: the replay is the trigger.
    ///
    /// An empty `subjects` set is refused: a replay that names nothing would
    /// re-fetch everything the source ever served, which is a corpus pull.
    pub fn refetch_for_replay(
        &mut self,
        platform: &mut Platform,
        subjects: &BTreeSet<String>,
        period: DataPeriod,
        at: Timestamp,
    ) -> Result<Vec<ReFetchFinding>> {
        if subjects.is_empty() {
            return Err(Error::invalid(
                "a replay re-fetch names the subjects it touches; an empty set would re-fetch \
                 every extent the source ever served, which copies a corpus by another route",
            ));
        }
        self.refetch_matching(platform, REFETCH_BUDGET, at, |reference| {
            reference.range().overlaps(&period)
                && reference
                    .symbols()
                    .iter()
                    .any(|symbol| subjects.contains(symbol))
        })
    }

    fn refetch_matching(
        &mut self,
        platform: &mut Platform,
        budget: usize,
        at: Timestamp,
        wanted: impl Fn(&DataReference) -> bool,
    ) -> Result<Vec<ReFetchFinding>> {
        platform.refuse_removed_source(self.admitted.source_id())?;
        if let Err(refusal) = self
            .admission
            .check(at)
            .and_then(|decision| AdmittedSource::from_decision(&decision, self.feed.manifest()))
        {
            platform.withdraw_source(self.admitted.source_id());
            return Err(refusal);
        }
        let held: Vec<DataReference> = platform
            .reference_ledger()
            .references()
            .filter(|reference| {
                reference.source_id() == self.admitted.source_id()
                    && matches!(
                        reference.origin(),
                        SourceOrigin::Discovered | SourceOrigin::CatalogueAdmitted
                    )
                    && wanted(reference)
            })
            .cloned()
            .collect();
        let findings = {
            let mut fetcher = TransportRefetcher::new(self.feed.transport_mut());
            self.refetch.run(&held, &mut fetcher, budget, at)?
        };
        // One finding per reference, in order: the driver skips only the
        // origins filtered out above, so the two line up.
        for (finding, reference) in findings.iter().zip(&held) {
            if finding.check == Some(RevisionCheck::Unretrievable) {
                platform.mark_unretrievable(
                    reference,
                    &format!(
                        "a re-fetch through the manifest's locator found the extent withdrawn, \
                         denied or unanswered ({} consecutive failure(s))",
                        finding.consecutive_failures
                    ),
                    at,
                )?;
            }
        }
        for (finding, reference) in findings.iter().zip(&held) {
            if let (Some(RevisionCheck::Revised { now, .. }), Some(served)) =
                (&finding.check, &finding.served)
            {
                let revised =
                    reference.revised_by_refetch(now, served.bytes, served.etag.clone(), at)?;
                platform.record_reference(revised, at)?;
            }
        }
        let withdrawn = findings
            .iter()
            .filter(|finding| finding.check == Some(RevisionCheck::Unretrievable))
            .count();
        platform.record_refetch_health(self.admitted.source_id(), findings.len(), withdrawn)?;
        Ok(findings)
    }

    /// Release what `open` acquired, at an instant the caller owns, after
    /// sealing whatever the tick lake still buffers. Both are asked: a lake
    /// that cannot be sealed does not keep the session open, and a failed
    /// release on top of a failed seal is appended rather than lost.
    pub fn shutdown(&mut self, at: Timestamp) -> Result<()> {
        let sealed = self.feed.flush_tick_lake().map(|_| ());
        let released = self.feed.shutdown(at);
        match sealed {
            Ok(()) => released,
            Err(error) => Err(error.and_release(released)),
        }
    }

    pub fn descriptor(&self) -> qip_market_ingestion::adapter::SourceDescriptor {
        self.feed.descriptor()
    }
}

#[cfg(test)]
mod tests {
    //! Code review (should-fix): `Self::open`'s admission check ran after
    //! `ConnectorFeed::open` had already opened a transport, and a refusal
    //! there released nothing but `Drop` — silently, and never through
    //! `ConnectorFeed::shutdown`, the release every exit past this
    //! constructor uses (`with_release` in `main.rs`). Inert today, since
    //! every shipped `SourceConnector::shutdown` is the trait's no-op
    //! default, but the admission gate is exactly what a lapsed or
    //! misdeclared licence trips.
    //!
    //! `Self::open` itself opens a real socket through the egress proxy and
    //! cannot be driven from a unit test; `Self::over_transport_admitted_by`
    //! runs the identical two-step construction — admit, then open, then
    //! `AdmittedSource::from_decision` — over a caller-supplied transport,
    //! so this test drives that seam instead and pins the same `match`
    //! shape `Self::open` now shares with it.

    // The workspace denies `panic_in_result_fn` for production code; in a
    // test the assertion is the deliverable and `?` keeps the setup readable.
    #![allow(clippy::panic_in_result_fn)]

    use super::*;
    use qip_market_ingestion::connector::checkpoint::Cursor;
    use qip_market_ingestion::connector::emulator::SourceEmulator;
    use qip_market_ingestion::connector::envelope::RawEvent;
    use qip_market_ingestion::connectors::CoinbaseTickerConnector;
    use std::sync::Mutex;

    /// A connector that records whether it was shut down, and otherwise
    /// answers nothing: decoding and mapping are never reached by this test,
    /// since the failure under test happens before the first poll.
    #[derive(Debug)]
    struct ShutdownSpy {
        manifest: SourceManifest,
        shut_down: Arc<Mutex<bool>>,
    }

    impl SourceConnector for ShutdownSpy {
        fn manifest(&self) -> &SourceManifest {
            &self.manifest
        }

        fn decode(&self, _payload: &serde_json::Value, _cursor: &Cursor) -> Result<Vec<RawEvent>> {
            Ok(Vec::new())
        }

        fn map(&self, _event: &RawEvent, _ingest_time: Timestamp) -> Result<SensedRecord> {
            Err(qip_core::error::Error::invalid(
                "the spy decodes no events, so it maps none",
            ))
        }

        fn shutdown(&mut self, at: Timestamp) -> Result<()> {
            let _ = at;
            *self
                .shut_down
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
            Ok(())
        }
    }

    /// A manifest `AdmittedSource::from_decision` refuses *after* the feed
    /// is open still releases the feed, through `ConnectorFeed::shutdown`
    /// rather than only through `Drop`.
    ///
    /// The admission gate itself must succeed for this to test the seam it
    /// claims to: the catalogue's real Coinbase entry, the manifest's own
    /// licensing class and both required usages all agree, so the refusal
    /// below comes from `from_decision`'s own category check and not from
    /// `StandingAdmission::over` refusing earlier — before any transport
    /// exists at all, which would prove nothing about this seam.
    ///
    /// Mutated by reverting the `match` in `over_transport_admitted_by` to
    /// `AdmittedSource::from_decision(&decision, feed.manifest())?` —
    /// confirmed the refusal still fires (the `?` still propagates it) but
    /// `*shut_down.lock()` reads `false`, and the assertion that the feed
    /// was released fails; restored.
    #[test]
    fn an_admission_refusal_after_the_feed_opens_still_releases_it() -> Result<()> {
        let at = Timestamp::from_secs(1_760_000_000);
        let mut manifest = CoinbaseTickerConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        // No §7.6.1 category: the one failure `over_transport_admitted_by`
        // cannot avoid by construction, since `over_transport` — unlike
        // `ConnectorFeed::open` — never calls `SourceManifest::validate`.
        manifest.category = None;
        let shut_down = Arc::new(Mutex::new(false));
        let connector = ShutdownSpy {
            manifest: manifest.clone(),
            shut_down: shut_down.clone(),
        };
        let body = r#"{"ask":"64231.55","bid":"64230.11","volume":"9184.4","trade_id":712553481,"price":"64230.99","size":"0.0018","time":"2026-08-27T00:00:00Z"}"#;
        let transport = SourceEmulator::serving(manifest.endpoint.path.clone(), body);
        let entries = qip_data_finder::admission::catalogue()?;

        let error = ConnectorArm::over_transport_admitted_by(
            &entries,
            Box::new(connector),
            manifest,
            Box::new(transport),
            &RegistrationRegistry::shipped(),
            7,
            at,
        )
        .expect_err("a manifest declaring no §7.6.1 category was admitted");
        assert!(
            error.message().contains("category"),
            "the premise failed: this is not the category refusal this test means to drive: {}",
            error.message()
        );
        assert!(
            *shut_down
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
            "the feed opened by `over_transport_admitted_by` was not released when the \
             admission check that followed refused it"
        );
        Ok(())
    }

    /// R12-DATA-8013: an arm's fetch manifest grants the usage the gate's
    /// decision recorded, not a hard-coded `Usage::Research`.
    ///
    /// Mutation: pass `Usage::Research` to `with_document_manifests` in this
    /// arm — the entitlement assertion fails naming the usage.
    #[test]
    fn an_arm_manifest_grants_the_usage_the_licensing_decision_recorded() -> Result<()> {
        let at = Timestamp::from_secs(1_760_000_000);
        let mut manifest = CoinbaseTickerConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let connector = CoinbaseTickerConnector::new(
            manifest.clone(),
            "BTC-USD",
            qip_core::ObjectId::from_string("BTC-USD"),
            CoinbaseTickerConnector::VENUE,
        )?;
        let body = format!(
            r#"{{"ask":"64231.55","bid":"64230.11","volume":"9184.4","trade_id":712553481,"price":"64230.99","size":"0.0018","time":"{}"}}"#,
            at.to_rfc3339()
        );
        let transport = SourceEmulator::serving(manifest.endpoint.path.clone(), body);
        let mut arm = ConnectorArm::over_transport(
            Box::new(connector),
            manifest,
            Box::new(transport),
            &RegistrationRegistry::shipped(),
            7,
            at,
        )?;
        let record = arm
            .scout_poll(at)?
            .ok_or_else(|| Error::not_found("the premise: the scout poll returned a record"))?;
        let v2 = record
            .manifest()
            .v2()
            .ok_or_else(|| Error::not_found("the premise: the record carries a v2 manifest"))?;
        let qip_contracts::governance::Entitlement::Granted { usage, .. } = v2.entitlement() else {
            return Err(Error::invalid("the v2 manifest grants no usage"));
        };
        assert_ne!(
            *usage,
            qip_contracts::governance::Usage::Research,
            "premise: the decision does not record Research as the usage"
        );
        assert_eq!(
            *usage,
            qip_data_finder::admission::REQUIRED_USAGES[0],
            "the manifest grants a usage the licensing decision did not record"
        );
        Ok(())
    }

    #[test]
    fn a_pack_is_kept_only_when_measured_and_smaller_than_its_source() {
        assert_eq!(keepable(Some((40, 400))), Some((40, 400)));
        assert_eq!(keepable(Some((400, 400))), None, "as large as the body");
        assert_eq!(keepable(Some((401, 400))), None, "larger than the body");
        assert_eq!(keepable(None), None, "never measured");
    }

    #[test]
    fn the_knowledge_pack_switch_is_off_unless_it_says_store() {
        let unset = |_: &str| None;
        assert!(matches!(knowledge_packs_enabled(&unset), Ok(false)));
        let say = |value: &'static str| move |_: &str| Some(value.to_string());
        assert!(matches!(knowledge_packs_enabled(&say("off")), Ok(false)));
        assert!(matches!(knowledge_packs_enabled(&say("store")), Ok(true)));
        assert!(knowledge_packs_enabled(&say("yes")).is_err());
        assert!(knowledge_packs_enabled(&say("")).is_err());
    }

    fn lake(value: &str) -> Result<Option<TickLakeSettings>> {
        TickLakeSettings::from_lookup(&|name| {
            (name == TICK_LAKE_RETENTION_VARIABLE).then(|| value.to_string())
        })
    }

    /// A retention right is a reading of a vendor's terms, so the variable
    /// says exactly what may be kept and anything it does not say is
    /// refused: an unknown class, a right that does not exist, a class
    /// named twice. Unset means no lake at all. Mutation: default an
    /// unknown right to `canonical` instead of refusing — the `keep-all`
    /// assertion fails.
    #[test]
    fn a_tick_lake_retention_list_admits_only_what_it_names() -> Result<()> {
        assert!(
            TickLakeSettings::from_lookup(&|_| None)?.is_none(),
            "unset is no lake"
        );
        let settings = lake("public=canonical, internal=canonical")?
            .ok_or_else(|| qip_core::error::Error::not_found("settings"))?;
        assert_eq!(
            settings.retention.get("public"),
            Some(&RetentionRight {
                canonical: true,
                raw: false
            })
        );
        assert_eq!(
            settings.retention.get("internal"),
            Some(&RetentionRight {
                canonical: true,
                raw: false
            })
        );
        assert!(!settings.retention.contains_key("licensed"));
        assert!(lake("public=keep-all").is_err());
        assert!(lake("vendorx=canonical").is_err());
        assert!(lake("public=canonical,public=canonical+raw").is_err());
        assert!(lake("public").is_err());
        Ok(())
    }

    /// R12-DATA-1039: rights may be read per venue. A `venue/<name>` entry
    /// is `canonical` or `none` and nothing else, and a venue named twice or
    /// with a raw right is refused, as a class is. The class entry in the
    /// same list keeps the parse from passing on a list that admits only
    /// venues.
    ///
    /// Mutation: drop the `venues.insert` duplicate check — the twice-named
    /// venue assertion fails.
    #[test]
    fn a_venue_right_is_canonical_or_none_and_names_a_venue_once() -> Result<()> {
        let settings = lake("public=canonical, venue/coinbase=none, venue/kraken=canonical")?
            .ok_or_else(|| qip_core::error::Error::not_found("settings"))?;
        assert!(settings.retention.contains_key("public"));
        assert_eq!(settings.venues.len(), 2);
        assert!(!settings.venues["coinbase"].canonical);
        assert!(settings.venues["kraken"].canonical);
        assert!(lake("venue/coinbase=canonical,venue/coinbase=none").is_err());
        assert!(lake("venue/coinbase=canonical+raw").is_err());
        assert!(lake("venue/=canonical").is_err());
        Ok(())
    }

    /// ADR 0416: every arm here is a connector, and a connector's payload
    /// is external content the lake keeps the hash of and never the bytes
    /// (R12-DATA-2014). Until 2026-11-12 `canonical+raw` was admitted, and a
    /// lake given it sealed a fetched ticker object whole in its raw slot.
    /// The right is now refused by name, so a deployment that asks for raw
    /// retention stops rather than running on a right it cannot have. The
    /// premise — the same class admitted at `canonical` — keeps the refusal
    /// from passing on a parser that refuses everything.
    ///
    /// Mutation: map `canonical+raw` back to `RetentionRight { canonical:
    /// true, raw: true }` — the refusal assertion fails.
    #[test]
    fn a_raw_retention_right_is_refused_because_a_connector_payload_never_reaches_the_raw_slot()
    -> Result<()> {
        assert!(
            lake("public=canonical")?.is_some(),
            "premise: the class is admitted at canonical"
        );
        let refused = match lake("public=canonical+raw") {
            Ok(_) => panic!("a raw retention right was admitted for a connector arm"),
            Err(error) => error.message().to_string(),
        };
        assert!(
            refused.contains("ADR 0416") && refused.contains("`canonical+raw`"),
            "the refusal does not name its reason: {refused}"
        );
        assert!(lake("public=canonical, internal=canonical+raw").is_err());
        Ok(())
    }
}
