//! The connector SDK as a [`DataAdapter`], so a worked connector can drive the
//! decision loop.
//!
//! The SDK's runtime speaks in [`MarketEventEnvelope`]s and the loop's feed
//! speaks in [`SensedRecord`]s; this is the bridge, and it is deliberately
//! thin. Everything with judgement in it — rate limits, retries, dedup on the
//! stable fingerprint, knowability withholding, quarantine — stays in
//! [`ConnectorRuntime`], where its own tests live. A bridge that re-made any
//! of those decisions would be a second ingestion discipline wearing the
//! first one's name.
//!
//! # The egress address is the deployment's, never the manifest's
//!
//! Shipped manifests carry no `base_url`, because the workspace transport
//! speaks plaintext HTTP/1.1 and the worked sources are HTTPS-only: the
//! address of a TLS-terminating egress proxy is deployment configuration, and
//! [`ConnectorFeed::open`] takes it as an argument and refuses an `https`
//! address by name rather than downgrading it — a fallback to plaintext
//! against the vendor would put every request on the wire in clear.

use crate::adapter::{DataAdapter, SensedRecord, SourceDescriptor};
use crate::connector::checkpoint::Checkpoint;
use crate::connector::digest::FetchDigest;
use crate::connector::evidence::CheckedEvidence;
use crate::connector::journal::{StreamJournal, StreamLedger};
use crate::connector::runtime::{ConnectorRuntime, RuntimeConfig};
use crate::connector::transport::{HttpSourceTransport, SourceTransport};
use crate::connector::{SourceConnector, manifest::SourceManifest};
use crate::connectors::{
    AlpacaBarsConnector, CoinbaseTickerConnector, EcbKeyRatesConnector, FrankfurterRatesConnector,
    KalshiMarketsConnector, NwsStationObservationsConnector, NyFedEffrConnector,
};
use qip_core::error::{Error, Result};
use qip_core::kv::KeyValueStore;
use qip_core::{ObjectId, Timestamp};
use qip_events::Topic;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// The sources this build can open by name.
///
/// A closed set, deliberately: opening a source is preceded by a licensing
/// evaluation, and an evaluation must name the thing it evaluated. A string
/// that could name any URL would let configuration reach past the catalogue.
///
/// Being named here is not being admitted: Kalshi and Alpaca are ADR 0034
/// candidates whose terms are unread, and `qip_data_finder::admission::admit`
/// refuses both. They are listed so that a deployment can select them the
/// day the gate admits them, and so the catalogue's own integrity check —
/// an entry for a source no build carries is decoration — holds for them.
pub const KNOWN_SOURCES: &[&str] = &[
    CoinbaseTickerConnector::SOURCE_ID,
    FrankfurterRatesConnector::SOURCE_ID,
    EcbKeyRatesConnector::SOURCE_ID,
    NyFedEffrConnector::SOURCE_ID,
    NwsStationObservationsConnector::SOURCE_ID,
    KalshiMarketsConnector::SOURCE_ID,
    AlpacaBarsConnector::SOURCE_ID,
];

/// The symbols the shipped Alpaca manifest fetches, each with the instrument
/// it maps to. Hard-coded beside Coinbase's `BTC-USD` for the same reason:
/// the mapping is the composition root's decision and the root does not
/// carry one yet.
fn alpaca_instruments() -> BTreeMap<String, ObjectId> {
    ["AAPL", "MSFT"]
        .into_iter()
        .map(|symbol| (symbol.to_string(), ObjectId::from_string(symbol)))
        .collect()
}

/// The topic a named source's records are published under.
///
/// A [`SourceDescriptor`] that claimed [`Topic::MarketTick`] for a connector
/// that actually emits [`crate::adapter::SensedRecord::Macro`] would tell a
/// consumer reading the descriptor to expect a topic that never arrives —
/// the mistake this function exists to make impossible to copy-paste into a
/// second connector, which is exactly how it reached this bridge in the
/// first place: [`Self::over_transport`] used to hard-code
/// [`Topic::MarketTick`] for every source.
fn topic_for(source_id: &str) -> Result<Topic> {
    match source_id {
        CoinbaseTickerConnector::SOURCE_ID => Ok(Topic::MarketTick),
        FrankfurterRatesConnector::SOURCE_ID => Ok(Topic::MacroUpdated),
        EcbKeyRatesConnector::SOURCE_ID => Ok(Topic::MacroUpdated),
        NyFedEffrConnector::SOURCE_ID => Ok(Topic::MacroUpdated),
        NwsStationObservationsConnector::SOURCE_ID => Ok(Topic::AlternativeDataReceived),
        KalshiMarketsConnector::SOURCE_ID => Ok(Topic::MarketQuote),
        AlpacaBarsConnector::SOURCE_ID => Ok(Topic::MarketBar),
        other => Err(Error::invalid(format!(
            "{other:?} names no connector this build carries; the known sources are: {}",
            KNOWN_SOURCES.join(", ")
        ))),
    }
}

/// The shipped manifest of a named source.
///
/// For a caller that needs what the manifest declares — its licensing
/// class, its category, its schema — without opening the source: the
/// licensing gate, and a root admitting a replay recorded from a connector
/// to the reference ledger under that connector's own admission. Reading it
/// does not construct a connector and touches no socket.
pub fn shipped_manifest(source_id: &str) -> Result<SourceManifest> {
    match source_id {
        CoinbaseTickerConnector::SOURCE_ID => CoinbaseTickerConnector::shipped_manifest(),
        FrankfurterRatesConnector::SOURCE_ID => FrankfurterRatesConnector::shipped_manifest(),
        EcbKeyRatesConnector::SOURCE_ID => EcbKeyRatesConnector::shipped_manifest(),
        NyFedEffrConnector::SOURCE_ID => NyFedEffrConnector::shipped_manifest(),
        NwsStationObservationsConnector::SOURCE_ID => {
            NwsStationObservationsConnector::shipped_manifest()
        }
        KalshiMarketsConnector::SOURCE_ID => KalshiMarketsConnector::shipped_manifest(),
        AlpacaBarsConnector::SOURCE_ID => AlpacaBarsConnector::shipped_manifest(),
        other => Err(Error::invalid(format!(
            "{other:?} names no connector this build carries; the known sources are: {}",
            KNOWN_SOURCES.join(", ")
        ))),
    }
}

/// The topics a named source's records are published under — the set a
/// replay claiming to have been recorded from that source must stay inside.
///
/// One topic per shipped connector today, because each emits one kind of
/// record; a `Vec` so a connector that legitimately emits two is a change
/// here and not a second function. This is what lets a composition root
/// refuse a bars file headed `# recorded-from: coinbase-spot-ticker` at
/// start-up: the Coinbase connector has never emitted a bar, so a file that
/// says it recorded one from it is mislabelled, and a mislabelled file
/// researched under a vendor's licence attributes that licence to bytes the
/// vendor never served.
pub fn shipped_topics(source_id: &str) -> Result<Vec<Topic>> {
    Ok(vec![topic_for(source_id)?])
}

/// The committed issuer registry (ADR 0139 decision 1, ADR 0508 decision 1),
/// as reviewed: `issuer-registry.json` beside this crate's manifest, embedded
/// at build so the binary carries exactly the registry its commit holds and
/// no deployment setting can widen it. No key is ever fetched from a source.
pub const COMMITTED_ISSUER_REGISTRY: &str = include_str!("../issuer-registry.json");

/// [`COMMITTED_ISSUER_REGISTRY`], admitted as of `at`. Every connector feed
/// installs it, so a source the registry lists is verified on every path a
/// deployment takes. A registry that does not admit — a key expired since it
/// was committed among them — stops the feed from opening and names the
/// key: scoring that issuer as unsigned without saying so would be a quiet
/// downgrade nobody chose.
pub fn committed_issuer_registry(at: Timestamp) -> Result<qip_evidence::IssuerRegistry> {
    qip_evidence::IssuerRegistry::from_json(COMMITTED_ISSUER_REGISTRY, at).map_err(|error| {
        Error::invalid(format!(
            "the committed issuer registry (qip-market-ingestion/issuer-registry.json) is not \
             admissible: {}",
            error.message()
        ))
    })
}

/// The licensing class a named source's shipped manifest declares.
///
/// For the gate that must run *before* the source is opened: the caller
/// compares this against its catalogue's evaluation, and a disagreement
/// between the two claims refuses the source.
pub fn shipped_class(source_id: &str) -> Result<qip_financial::quality::LicensingClass> {
    Ok(shipped_manifest(source_id)?.licensing)
}

/// A live connector, its transport and its runtime, behind the loop's own
/// adapter contract.
///
/// Both trait objects are `Send`, and the bound is load-bearing rather than
/// decorative: `qip-api` holds its feed behind a mutex that every request
/// thread can reach, and a `Mutex<T>` is shareable only when `T` can move
/// between threads. Every connector and transport this crate ships is plain
/// data and satisfies it; a future one holding a thread-local handle would
/// be refused here at compile time rather than discovered as a data race in
/// a request handler.
#[derive(Debug)]
pub struct ConnectorFeed {
    connector: Box<dyn SourceConnector + Send>,
    transport: Box<dyn SourceTransport + Send>,
    runtime: ConnectorRuntime,
    descriptor: SourceDescriptor,
    /// The durable record of the stream, when a caller has given this feed a
    /// store to keep one on. `None` is a feed whose figures die with the
    /// process — the correct shape for a contract test driving an emulator,
    /// and the wrong one for anything measuring a source *sustained*.
    journal: Option<StreamJournal>,
    /// Evidence for records this feed has released and nobody has yet
    /// collected, oldest first, bounded at [`PENDING_EVIDENCE_CAPACITY`].
    pending_evidence: VecDeque<CheckedEvidence>,
    /// Evidence dropped because nobody collected it before the bound.
    evidence_dropped: u64,
    /// Where released ticks, quotes and trades are sealed, when the
    /// composition root opened a lake for them (R12-DATA-2004).
    tick_lake: Option<qip_storage::tick_capture::TickLakeWriter>,
    /// Captures the lake writer refused or failed, and the last reason.
    tick_lake_failures: u64,
    tick_lake_last_failure: Option<String>,
    /// Knowledge packs released polls produced and nobody has yet collected,
    /// each beside its `(pack bytes, body bytes)` footprint, oldest first,
    /// bounded at [`PENDING_PACK_CAPACITY`] (R12-DATA-1041).
    pending_packs: VecDeque<PendingPack>,
    /// What this feed's fetches are entitled to, when the root states it
    /// (R12-DATA-8013). `None` produces no manifest: a manifest with a guessed
    /// licence would record a right nobody granted.
    manifest_terms: Option<(String, qip_contracts::governance::Usage)>,
    /// Version-2 manifests of accepted fetches nobody has collected, oldest
    /// first, bounded at [`PENDING_MANIFEST_CAPACITY`].
    pending_manifests: VecDeque<qip_financial::manifest::SourceManifest>,
    /// Manifests that could not be formed, with the last reason.
    manifest_failures: u64,
}

/// Document manifests held for collection.
pub const PENDING_MANIFEST_CAPACITY: usize = 1_024;

/// A knowledge pack a released poll produced, with the encoded size of the
/// pack and of the body it was derived from, where the pack encoded.
pub type PendingPack = (
    qip_contracts::knowledge_pack::KnowledgePack,
    Option<(u64, u64)>,
);

/// Knowledge packs a feed holds for its caller before dropping the oldest.
pub const PENDING_PACK_CAPACITY: usize = 1_024;

/// Checked evidence a feed holds for its caller before dropping the oldest.
/// One poll's worth at the largest shipped batch cap, several times over: a
/// root that collects every cycle never reaches it, and one that never
/// collects cannot grow this without bound.
pub const PENDING_EVIDENCE_CAPACITY: usize = 4_096;

impl ConnectorFeed {
    /// Open a named source through the egress proxy at `base_url`.
    ///
    /// The caller is expected to have run the licensing gate first — the
    /// composition root does, and refuses to construct this without a
    /// permitted assessment — but the manifest still travels with its own
    /// licensing class and the descriptor repeats it, so a record's
    /// provenance says what its source's terms were wherever it ends up.
    pub fn open(source_id: &str, base_url: &str, seed: u64, at: Timestamp) -> Result<Self> {
        // Loopback or nothing, decided by the transport's own gate beside
        // its parser. Until 2026-09-12 this refused `https` alone, and the
        // loopback rule lived in `variables.tf`; then a gate here parsed the
        // address a second way and disagreed with the transport about what
        // its host was. Here as well as in every root's parser, so a root
        // that reaches the feed by another path is refused too.
        qip_transport::http::require_loopback_egress(base_url)?;
        let (connector, mut manifest): (Box<dyn SourceConnector + Send>, SourceManifest) =
            match source_id {
                CoinbaseTickerConnector::SOURCE_ID => {
                    let manifest = CoinbaseTickerConnector::shipped_manifest()?;
                    let connector = CoinbaseTickerConnector::new(
                        manifest.clone(),
                        "BTC-USD",
                        ObjectId::from_string("BTC-USD"),
                        "COINBASE",
                    )?;
                    (Box::new(connector), manifest)
                }
                FrankfurterRatesConnector::SOURCE_ID => {
                    let manifest = FrankfurterRatesConnector::shipped_manifest()?;
                    let connector = FrankfurterRatesConnector::new(manifest.clone())?;
                    (Box::new(connector), manifest)
                }
                EcbKeyRatesConnector::SOURCE_ID => {
                    let manifest = EcbKeyRatesConnector::shipped_manifest()?;
                    let connector = EcbKeyRatesConnector::new(manifest.clone())?;
                    (Box::new(connector), manifest)
                }
                NyFedEffrConnector::SOURCE_ID => {
                    let manifest = NyFedEffrConnector::shipped_manifest()?;
                    let connector = NyFedEffrConnector::new(manifest.clone())?;
                    (Box::new(connector), manifest)
                }
                NwsStationObservationsConnector::SOURCE_ID => {
                    let manifest = NwsStationObservationsConnector::shipped_manifest()?;
                    let connector = NwsStationObservationsConnector::new(manifest.clone())?;
                    (Box::new(connector), manifest)
                }
                KalshiMarketsConnector::SOURCE_ID => {
                    let manifest = KalshiMarketsConnector::shipped_manifest()?;
                    let connector = KalshiMarketsConnector::new(manifest.clone())?;
                    (Box::new(connector), manifest)
                }
                AlpacaBarsConnector::SOURCE_ID => {
                    let manifest = AlpacaBarsConnector::shipped_manifest()?;
                    let connector =
                        AlpacaBarsConnector::new(manifest.clone(), alpaca_instruments())?;
                    (Box::new(connector), manifest)
                }
                other => {
                    return Err(Error::invalid(format!(
                        "{other:?} names no connector this build carries. The known sources are: {}. \
                     A source outside this list has no licensing evaluation on file, and an \
                     unevaluated source is refused rather than fetched",
                        KNOWN_SOURCES.join(", ")
                    )));
                }
            };
        manifest.endpoint.base_url = Some(base_url.to_string());
        manifest.validate()?;

        let transport = Box::new(HttpSourceTransport::connect(&manifest)?);
        Self::over_transport(connector, manifest, transport, seed, at)
    }

    /// The same assembly over a caller-supplied transport.
    ///
    /// This is how the contract tests drive the bridge against the recorded
    /// emulator with no socket, through the identical runtime path a
    /// deployment takes — the only difference between a test and production
    /// is the transport, which is the difference it should be.
    pub fn over_transport(
        connector: Box<dyn SourceConnector + Send>,
        manifest: SourceManifest,
        transport: Box<dyn SourceTransport + Send>,
        seed: u64,
        at: Timestamp,
    ) -> Result<Self> {
        let topic = topic_for(&manifest.source_id)?;
        let descriptor = SourceDescriptor {
            name: manifest.source_id.clone(),
            provider: manifest.provider.clone(),
            licensing: manifest.licensing,
            topics: vec![topic],
            expected_latency: manifest.poll_interval(),
            production_requirement: None,
        };
        let issuers = std::sync::Arc::new(committed_issuer_registry(at)?);
        let mut runtime = ConnectorRuntime::new(
            manifest,
            RuntimeConfig::seeded(seed).with_issuer_registry(issuers),
        )?;
        let mut boxed = connector;
        let mut transport = transport;
        runtime.connect(boxed.as_mut(), transport.as_mut(), at)?;
        Ok(Self {
            connector: boxed,
            transport,
            runtime,
            descriptor,
            journal: None,
            pending_evidence: VecDeque::new(),
            evidence_dropped: 0,
            tick_lake: None,
            tick_lake_failures: 0,
            tick_lake_last_failure: None,
            pending_packs: VecDeque::new(),
            manifest_terms: None,
            pending_manifests: VecDeque::new(),
            manifest_failures: 0,
        })
    }

    /// Record a version-2 manifest for every fetch the platform accepts
    /// (R12-DATA-8013), granting `usage` on `dataset`. The freshness bound is
    /// the source's own `freshness_sla_ms` past the retrieval instant, and the
    /// grant lapses with it: no registration states an expiry and one is not
    /// invented, so the entitlement is no longer than the bytes are fresh.
    #[must_use]
    pub fn with_document_manifests(
        mut self,
        dataset: impl Into<String>,
        usage: qip_contracts::governance::Usage,
    ) -> Self {
        self.manifest_terms = Some((dataset.into(), usage));
        self
    }

    /// Take the manifests of the fetches accepted since the last call, oldest
    /// first, for the composition root to seal.
    pub fn drain_document_manifests(&mut self) -> Vec<qip_financial::manifest::SourceManifest> {
        self.pending_manifests.drain(..).collect()
    }

    /// Manifests that could not be formed.
    pub const fn manifest_failures(&self) -> u64 {
        self.manifest_failures
    }

    /// The manifest this feed was opened from — the declared category, the
    /// schema contract and the licensing class a composition root needs to
    /// build the source's admission for the kernel's reference ledger.
    pub const fn manifest(&self) -> &SourceManifest {
        self.runtime.manifest()
    }

    /// Keep this stream's record on `store`, and resume where the last process
    /// left off.
    ///
    /// # The gap this closes
    ///
    /// Every piece of the restart story existed before this method and none of
    /// them met: [`StreamJournal`] recorded sessions, both time axes and the
    /// dedup ratio durably, [`Self::checkpoint`] could take a resume position
    /// and [`Self::resume`] could apply one — and the only caller that ever put
    /// the four calls in the right order was a test. The two composition roots
    /// that construct a `ConnectorFeed` called none of them, so every restart
    /// began with an empty dedup window and republished the source's whole
    /// table as new observations, and the figures an operator would need to
    /// claim a source had streamed for a week reset to zero at each start-up.
    /// A control correct in every part and assembled by nobody is not a
    /// control; it is the shape of one.
    ///
    /// So the ordering lives here, one seam below the root, where it cannot be
    /// got wrong by a root that forgets a step.
    ///
    /// # Why this must precede the first poll
    ///
    /// [`crate::connector::DedupWindow::restore`] refuses a window that has
    /// already observed something, so calling this after a poll returns that
    /// refusal rather than a partial restore. Refusing is the point: a feed
    /// that quietly restored half a window would suppress some redeliveries and
    /// republish others, and no downstream figure would show which.
    ///
    /// Returns the number of fingerprints taken from the previous session's
    /// checkpoint. Zero is not a failure — it is a first session, or a
    /// checkpoint that genuinely carried nothing — but it does mean the next
    /// poll will republish whatever the source re-serves, which is worth a log
    /// line at a root.
    pub fn journal_to(&mut self, store: Arc<dyn KeyValueStore>) -> Result<usize> {
        if self.journal.is_some() {
            return Err(Error::invalid(format!(
                "the `{}` feed already keeps a journal. Attaching a second would split one \
                 stream's record across two ledgers, and the session count each reported would \
                 be a fraction of the truth; open one journal per feed, at start-up",
                self.descriptor.name
            )));
        }
        let (journal, resumed) = StreamJournal::open(store, &self.descriptor.name)?;
        let taken = match resumed {
            Some(checkpoint) => self.runtime.resume(self.connector.as_mut(), &checkpoint)?,
            None => 0,
        };
        self.journal = Some(journal);
        Ok(taken)
    }

    /// What this stream has done across every process that carried it, when a
    /// journal is kept.
    ///
    /// `None` rather than an empty ledger for a feed with no store: a ledger of
    /// zeroes and a stream that has genuinely done nothing read identically,
    /// and the completion plan's seven-day bar is exactly the claim that
    /// confusion would corrupt.
    pub const fn ledger(&self) -> Option<&StreamLedger> {
        match &self.journal {
            Some(journal) => Some(journal.ledger()),
            None => None,
        }
    }

    /// Release what [`Self::open`] acquired, at an instant the caller owns.
    ///
    /// [`DataAdapter::stop`] carries no clock and the runtime's shutdown needs
    /// one, so the trait default stays a no-op here. What this replaces is a
    /// comment telling the composition root to call the runtime's shutdown
    /// directly — but `runtime` and `connector` are private and there was no
    /// accessor, so it named a call no root could make, and a node that
    /// stopped cleanly released the connector's session not at all.
    /// Nothing is committed here, deliberately. [`DataAdapter::poll`] commits
    /// the position on every poll, so the store already holds the window as of
    /// the last record; a second commit at shutdown would write the identical
    /// checkpoint and no test could tell whether it had run. A line no test can
    /// distinguish is a line that will one day be wrong without failing.
    pub fn shutdown(&mut self, at: Timestamp) -> Result<()> {
        self.runtime.shutdown(self.connector.as_mut(), at)
    }

    /// The cursor a restart would resume from, and the dedup window it would
    /// resume with.
    ///
    /// Exposed for the same reason: [`ConnectorRuntime::checkpoint`] is public
    /// and was unreachable through this bridge, so a restarted node had no
    /// cursor to resume from and would re-poll the manifest's whole window.
    pub fn checkpoint(&self, at: Timestamp) -> Checkpoint {
        self.runtime.checkpoint(at)
    }

    /// Restore the position and the dedup window the last process left.
    ///
    /// Returns the fingerprints taken. Call it before the first
    /// [`DataAdapter::poll`]: [`crate::connector::DedupWindow::restore`]
    /// refuses a window that has already observed something, so a resume after
    /// a poll is an error rather than a partial restore, and the error names
    /// what to do instead.
    ///
    /// This is the half of the restart story `checkpoint` could not tell on its
    /// own. Taking a checkpoint was reachable through this bridge and applying
    /// one was not, so a composition root could write a resume position it had
    /// no way to use — the same shape as a limit that cannot fire, one seam
    /// earlier.
    pub fn resume(&mut self, checkpoint: &Checkpoint) -> Result<usize> {
        self.runtime.resume(self.connector.as_mut(), checkpoint)
    }
}

impl ConnectorFeed {
    /// Poll the source, hand the fetch's digest to `reference` *before* the
    /// journal records the poll or the checkpoint commits, and release the
    /// records only if the reference was accepted.
    ///
    /// This is the seam a composition root polls through. `reference` is
    /// the platform's `reference_fetch`: the kernel's refusal to account for
    /// a fetch — a source it holds no admission for — used to arrive after
    /// this bridge had already recorded the poll and committed the cursor
    /// past it, so the root dropped the records, the next poll resumed past
    /// them, and a batch the platform had refused was gone with every
    /// counter reading a clean delivery. Now a refusal unwinds the runtime
    /// to where it stood before the poll — cursor, dedup window and ingest
    /// counters — records nothing, commits nothing and returns the refusal,
    /// so the next poll re-fetches the same extent and the platform gets to
    /// refuse or accept it again with the same records on offer.
    ///
    /// The topic is the bridge's to add — the runtime does not know it — and
    /// it is the one the descriptor already promises. A poll that was
    /// deferred, refused or decoded to nothing carries no digest and
    /// `reference` is not called.
    pub fn poll_referencing(
        &mut self,
        until: Timestamp,
        reference: &mut dyn FnMut(&FetchDigest) -> Result<()>,
    ) -> Result<Vec<SensedRecord>> {
        Ok(self
            .poll_referencing_identified(until, reference)?
            .into_iter()
            .map(|(record, _)| record)
            .collect())
    }

    /// [`Self::poll_referencing`], each released record paired with the id of
    /// the evidence claim the connector runtime checked for it (R12-EVID-1200).
    ///
    /// A `SensedRecord` carries no evidence id — the id is the event
    /// fingerprint, minted inside the runtime — so a root that wanted to act
    /// on the world fabric's verdict about a claim (`EvidenceIntake::withheld`)
    /// had no way to say which record the verdict was about. The runtime
    /// pushes a record and its claim together, so the two lists are aligned;
    /// a length mismatch is refused rather than paired by guess.
    pub fn poll_referencing_identified(
        &mut self,
        until: Timestamp,
        reference: &mut dyn FnMut(&FetchDigest) -> Result<()>,
    ) -> Result<Vec<(SensedRecord, String)>> {
        let before = self.runtime.snapshot();
        let mut report =
            self.runtime
                .poll(self.connector.as_mut(), self.transport.as_mut(), until)?;
        if let Some(digest) = report.digest.take() {
            let digest = match self.descriptor.topics.first() {
                Some(topic) => digest.with_topic(*topic),
                None => digest,
            };
            // The manifest is built before the fetch is referenced and before
            // anything is released (R12-DATA-8013): a fetch whose manifest
            // cannot be built is refused whole. Until 2026-12-04 the failure
            // was counted in a field nothing read and the records went out
            // anyway, so a payload could be ingested with no manifest at all
            // on exactly the fetches whose descriptor was wrong. Before the
            // reference, so a refused fetch leaves no ledger entry behind.
            let manifest = match self.manifest_terms.clone() {
                Some((dataset, usage)) => {
                    let fresh_until =
                        digest
                            .retrieved_at()
                            .saturating_add(qip_core::Duration::from_millis(
                                self.runtime.manifest().freshness_sla_ms,
                            ));
                    let entitlement = qip_contracts::governance::Entitlement::Granted {
                        dataset,
                        usage,
                        expires_at: fresh_until,
                    };
                    match digest.source_manifest(entitlement, fresh_until) {
                        Ok(manifest) => Some(manifest),
                        Err(refusal) => {
                            self.manifest_failures += 1;
                            self.runtime.unwind(before);
                            return Err(Error::invalid(format!(
                                "the fetch from `{}` is refused because no source manifest \
                                 could be built for it ({}); a payload is not ingested without \
                                 the descriptor that says how to read it again",
                                self.runtime.manifest().source_id,
                                refusal.message()
                            )));
                        }
                    }
                }
                None => None,
            };
            if let Err(refusal) = reference(&digest) {
                self.runtime.unwind(before);
                return Err(refusal);
            }
            if let Some(manifest) = manifest {
                if self.pending_manifests.len() == PENDING_MANIFEST_CAPACITY {
                    self.pending_manifests.pop_front();
                }
                self.pending_manifests.push_back(manifest);
            }
        }
        // The poll and the position it produced are written before the
        // records are released, as one journal step, and the error
        // propagates rather than being swallowed. A stream whose durable
        // record cannot be written is a stream nobody can afterwards say
        // anything true about, and the platform's own rule is that the louder
        // of two disagreeing claims is the wrong one. Committing per poll and
        // not at shutdown is the whole point: the failures being survived
        // here are the ones that do not run a shutdown.
        //
        // One step rather than `record` then `commit`, and unwound on
        // failure for the same reason a refused reference is. The runtime
        // advanced its cursor and dedup window above and the platform has
        // already referenced the fetch, so a journal that could not be
        // written would otherwise leave the records neither delivered nor
        // re-fetchable — the next poll would resume past them and drop the
        // re-served table as duplicates. And until 2026-09-12 the two were
        // two steps: a commit that failed after a successful record left the
        // in-memory ledger counting a poll the unwind was about to re-fetch,
        // so the re-fetch was billed twice, and the old commit order could
        // leave the durable checkpoint ahead of what was delivered. The
        // first repair made them one step over two keys, and stated that a
        // ledger write succeeding before a checkpoint write failed left the
        // durable ledger one poll ahead "until the next write". It did not
        // survive a crash: this failure propagates, the deep brain exits on
        // it, and the restart loaded that ledger, resumed from the older
        // checkpoint and billed the re-fetch again. `record_and_commit` now
        // writes ledger and checkpoint as one value under one key — one
        // `put`, atomic on the store's terms — so on any failure the store,
        // this process and the next process all stand at the last poll
        // that succeeded. Re-fetching is safe: `DataReferenceRecorded` is
        // idempotent on the extent and its hash, so the reference the
        // platform already holds is the same fact when it arrives again.
        let checkpoint = self.runtime.checkpoint(until);
        if let Some(journal) = self.journal.as_mut()
            && let Err(failure) = journal.record_and_commit(&report, until, &checkpoint)
        {
            self.runtime.unwind(before);
            return Err(failure);
        }
        // The evidence travels with the records it describes, released only
        // when they are: a refused or unrecorded poll above returned before
        // this line, so the evidence for records nobody received is never
        // handed up.
        // Released market records go to the lake after the journal has
        // committed them and before they are handed up. A capture that fails
        // does not fail the poll — the records are committed and the loop is
        // owed them — but it is counted and its reason kept, so a lake that
        // stopped receiving is a number on the feed and not a silence.
        if let Some(lake) = self.tick_lake.as_mut() {
            let entitlement = format!("{:?}", self.descriptor.licensing).to_ascii_lowercase();
            for envelope in &report.admitted {
                let captured = crate::connector::evidence::captured_of(
                    envelope.record(),
                    &self.descriptor.name,
                    &entitlement,
                    envelope.raw_payload(),
                );
                let outcome = match captured {
                    Ok(Some(event)) => lake.capture(event).map(|_| ()),
                    Ok(None) => Ok(()),
                    Err(error) => Err(error),
                };
                if let Err(error) = outcome {
                    self.tick_lake_failures = self.tick_lake_failures.saturating_add(1);
                    self.tick_lake_last_failure = Some(error.message().to_string());
                }
            }
        }
        // The pack travels like the evidence: only once the poll that
        // produced it has been referenced and committed, so a pack never
        // describes records nobody received.
        if let Some(pack) = report.knowledge_pack.take() {
            push_bounded(
                &mut self.pending_packs,
                (pack, report.knowledge_footprint),
                PENDING_PACK_CAPACITY,
            );
        }
        let evidence_ids: Vec<String> = report
            .evidence
            .iter()
            .map(|checked| checked.record.id.clone())
            .collect();
        if evidence_ids.len() != report.admitted.len() {
            self.runtime.unwind(before);
            return Err(Error::invalid(format!(
                "the runtime released {} record(s) with {} evidence claim(s); a record without \
                 its claim cannot be gated on the world fabric's verdict, so the poll is \
                 unwound and nothing is released",
                report.admitted.len(),
                evidence_ids.len()
            )));
        }
        // Refused evidence goes up with the released: its records stay in
        // quarantine, but the world fabric's detectors read the claims.
        for checked in report.evidence.into_iter().chain(report.refused_evidence) {
            if push_bounded(
                &mut self.pending_evidence,
                checked,
                PENDING_EVIDENCE_CAPACITY,
            ) {
                self.evidence_dropped = self.evidence_dropped.saturating_add(1);
            }
        }
        Ok(report
            .admitted
            .into_iter()
            .map(|envelope| envelope.into_record())
            .zip(evidence_ids)
            .collect())
    }

    /// Take the checked evidence for every record released since the last
    /// call, oldest first, for the world model's
    /// `WorldModel::absorb_evidence` (R12-EVID-2031). The poll path cannot
    /// return it — `DataAdapter` speaks only in records — so it waits here,
    /// bounded, for the composition root to collect.
    pub fn drain_evidence(&mut self) -> Vec<CheckedEvidence> {
        self.pending_evidence.drain(..).collect()
    }

    /// The transport this feed polls through, for asking the source for an
    /// extent again (R12-DATA-1037) over the same egress route, timeouts and
    /// credentials the original fetch used, rather than a second client
    /// nobody configured.
    pub fn transport_mut(&mut self) -> &mut dyn SourceTransport {
        self.transport.as_mut()
    }

    /// Take the knowledge packs every poll released since the last call
    /// produced, oldest first, each with its measured footprint, for the
    /// composition root to persist (R12-DATA-1041). Before this the pack was
    /// built and measured on every poll and dropped with the report.
    pub fn drain_knowledge_packs(&mut self) -> Vec<PendingPack> {
        self.pending_packs.drain(..).collect()
    }

    /// Seal the ticks, quotes and trades this feed releases into the lake
    /// `writer` holds. Entitlement is the source's licensing class, which
    /// the writer's retention policy must name.
    pub fn with_tick_lake(mut self, writer: qip_storage::tick_capture::TickLakeWriter) -> Self {
        self.tick_lake = Some(writer);
        self
    }

    /// Seal whatever the lake writer still buffers — at shutdown, or on a
    /// cadence the root chooses.
    pub fn flush_tick_lake(&mut self) -> Result<Vec<qip_storage::lake::SegmentRecord>> {
        match self.tick_lake.as_mut() {
            Some(lake) => lake.flush(),
            None => Ok(Vec::new()),
        }
    }

    /// Captures the lake writer refused or failed, and the last reason.
    pub fn tick_lake_failures(&self) -> (u64, Option<&str>) {
        (
            self.tick_lake_failures,
            self.tick_lake_last_failure.as_deref(),
        )
    }

    /// Evidence dropped at the bound because nobody collected it.
    pub const fn evidence_dropped(&self) -> u64 {
        self.evidence_dropped
    }
}

impl DataAdapter for ConnectorFeed {
    fn descriptor(&self) -> SourceDescriptor {
        self.descriptor.clone()
    }

    /// The adapter contract carries no place to hand a digest up, so this
    /// arm refuses rather than polling: a fetch released through it would be
    /// referenced by nobody, and until 2026-09-12 that is what it did — the
    /// digest was taken and dropped, silently, and a root that reached the
    /// connector through `dyn DataAdapter` fed the cycle bytes no ledger
    /// could later be asked about. Every root polls through
    /// [`Self::poll_referencing`]; a rig with no kernel passes a hook that
    /// accepts, and says so at the call site rather than here.
    fn poll(&mut self, until: Timestamp) -> Result<Vec<SensedRecord>> {
        Err(Error::denied(format!(
            "the `{}` connector cannot be polled through `DataAdapter::poll` at {}: the trait \
             carries no reference hook, so every fetch released this way would be a fetch no \
             ledger accounts for. Poll through `ConnectorFeed::poll_referencing` and hand the \
             digest to `Platform::reference_fetch`, or to a hook that accepts it if there is \
             deliberately no platform",
            self.descriptor.name,
            until.to_rfc3339()
        )))
    }

    // `stop` keeps the trait default. The runtime's own shutdown wants the
    // caller's clock for its final checkpoint, and the adapter contract does
    // not carry one; the root that owns the clock calls
    // [`ConnectorFeed::shutdown`], which this type exposes for exactly that.
}

/// Append `item`, dropping the oldest entry first when `queue` is at
/// `capacity`; true when one was dropped. One seam for both bounded queues,
/// so CodeQL's generated model, which reads `VecDeque::push_back` on a feed
/// holding a credential as a log write, has one site to report, not two.
fn push_bounded<T>(queue: &mut VecDeque<T>, item: T, capacity: usize) -> bool {
    let dropped = queue.len() >= capacity && queue.pop_front().is_some();
    queue.push_back(item);
    dropped
}

#[cfg(test)]
mod tests {
    //! Beside the code rather than in `tests/`: the property under test is
    //! that this bridge forwards the caller's instant into the runtime it
    //! privately holds, and `runtime` and `connector` are private fields no
    //! integration test can see either side of.

    use super::*;
    use crate::connector::checkpoint::Cursor;
    use crate::connector::emulator::SourceEmulator;
    use crate::connector::envelope::RawEvent;
    use std::sync::{Arc, Mutex};

    /// A connector that records the instant it was shut down at, and decodes
    /// nothing. `shutdown` is the only lifecycle call under test, and a real
    /// connector's is a no-op that would leave nothing to assert on. The
    /// shared cell is an `Arc<Mutex>` rather than an `Rc<Cell>` because the
    /// feed now demands a `Send` connector, and this spy is the one caller
    /// that would otherwise have been refused by the bound it exists to
    /// prove nothing real is refused by.
    #[derive(Debug)]
    struct ShutdownSpy {
        manifest: SourceManifest,
        shut_down_at: Arc<Mutex<Option<Timestamp>>>,
    }

    impl ShutdownSpy {
        fn read(cell: &Mutex<Option<Timestamp>>) -> Option<Timestamp> {
            *cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
        }
    }

    impl SourceConnector for ShutdownSpy {
        fn manifest(&self) -> &SourceManifest {
            &self.manifest
        }

        fn decode(&self, _payload: &serde_json::Value, _cursor: &Cursor) -> Result<Vec<RawEvent>> {
            Ok(Vec::new())
        }

        fn map(&self, _event: &RawEvent, _ingest_time: Timestamp) -> Result<SensedRecord> {
            Err(Error::invalid("the spy decodes no events, so it maps none"))
        }

        fn shutdown(&mut self, at: Timestamp) -> Result<()> {
            *self
                .shut_down_at
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(at);
            Ok(())
        }
    }

    fn instant(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).expect("a literal RFC 3339 instant")
    }

    /// A refused reference leaves the connector where it stood. The poll
    /// fetched a table and admitted three records; the caller's reference
    /// hook refuses; the cursor has not moved, the dedup window has not seen
    /// the records, no journal record or checkpoint was written, and the
    /// next poll fetches the same table again and delivers it — to a hook
    /// that accepts this time. Until 2026-09-12 the refusal arrived after
    /// the checkpoint had committed, and the batch was gone.
    ///
    /// Mutated by deleting the `self.runtime.unwind(before)` call —
    /// confirmed the cursor then moves on a refusal and the second poll
    /// delivers nothing because the dedup window already holds the table,
    /// failing both halves, then restored.
    #[test]
    fn a_refused_reference_leaves_the_checkpoint_where_it_was_and_the_next_poll_refetches() {
        let opened = instant("2026-08-27T00:00:00Z");
        let mut manifest =
            FrankfurterRatesConnector::shipped_manifest().expect("the shipped manifest parses");
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let table = r#"{"amount":1.0,"base":"EUR","date":"2026-08-26","rates":{"GBP":0.85898,"JPY":181.59,"USD":1.1622}}"#;
        // The emulator matches on a substring of the target, so one recorded
        // exchange on the manifest's path serves the health probe and the
        // fetch alike.
        let transport = Box::new(SourceEmulator::serving(
            manifest.endpoint.path.clone(),
            table,
        ));
        let connector = Box::new(
            FrankfurterRatesConnector::new(manifest.clone()).expect("the connector builds"),
        );
        let store: Arc<dyn qip_core::kv::KeyValueStore> =
            Arc::new(qip_storage::MemoryKeyValueStore::default());
        let mut feed = ConnectorFeed::over_transport(connector, manifest, transport, 7, opened)
            .expect("the emulator answers the health probe");
        feed.journal_to(store)
            .expect("a journal opens on an empty store");
        let before = feed.checkpoint(opened);
        assert!(
            feed.runtime.dedup().is_empty(),
            "premise: nothing has been seen before the first poll"
        );

        // The platform refuses to account for the fetch.
        let refused = feed
            .poll_referencing(opened, &mut |digest| {
                Err(Error::denied(format!(
                    "{} is not admitted to this platform's ledger",
                    digest.source_id()
                )))
            })
            .expect_err("a refused reference released the records anyway");
        assert!(
            refused.message().contains("not admitted"),
            "the refusal returned is not the hook's: {refused}"
        );
        let after_refusal = feed.checkpoint(opened);
        assert_eq!(
            after_refusal.cursor, before.cursor,
            "a refused reference moved the cursor past the records it refused"
        );
        assert!(
            feed.runtime.dedup().is_empty(),
            "a refused reference left the records in the dedup window, so the re-fetch would \
             drop them as duplicates"
        );
        assert_eq!(
            feed.ledger().map(|ledger| ledger.polls),
            Some(0),
            "a refused poll must not be recorded in the durable ledger"
        );

        // The next poll fetches the same table and, with the reference
        // accepted, delivers it.
        let later = opened.saturating_add(qip_core::Duration::from_secs(1));
        let mut referenced = 0usize;
        let records = feed
            .poll_referencing(later, &mut |_| {
                referenced += 1;
                Ok(())
            })
            .expect("the re-fetch delivers");
        assert_eq!(
            records.len(),
            3,
            "the three rates were re-fetched and released"
        );
        assert_eq!(referenced, 1, "the re-fetch was referenced exactly once");
        assert_ne!(
            feed.checkpoint(later).cursor,
            before.cursor,
            "an accepted reference commits the cursor past the records"
        );
        assert_eq!(feed.ledger().map(|ledger| ledger.polls), Some(1));
    }

    /// A base URL whose host is not loopback is refused before any socket
    /// is opened, at `open` itself and not only in a root's parser. Until
    /// 2026-09-12 `open` refused `https` alone, so a plaintext address off
    /// the instance built a transport and sent the health probe to whatever
    /// host it named in the clear. The refusal names loopback rather than
    /// the connection failure a real host would produce, which is how the
    /// test tells the gate from the network.
    ///
    /// Three rows are the ones earlier versions of the gate got wrong. The
    /// userinfo rows: a hand parser that split the authority on its last
    /// colon read `http://127.0.0.1:9105@evil.example/` as loopback, and
    /// only the transport's later refusal of userinfo kept the socket shut.
    /// The `localhost` rows: a name the resolver answers is not a verified
    /// loopback address, and Terraform admits only the literal. The
    /// port-less row: this test's own premise list admitted
    /// `http://127.0.0.1` until 2026-09-12, an address Terraform's
    /// `startswith("http://127.0.0.1:")` has never admitted and one that
    /// names no listener of the proxy's.
    ///
    /// The gate is `qip_transport::http::require_loopback_egress` and its
    /// own tests hold the parser, the port rule and the redaction; this one
    /// holds that `open` runs it. Mutated by making `open` skip the call —
    /// confirmed the `open` half then fails on the probe naming no loopback
    /// and this fails; restored.
    #[test]
    fn a_base_url_off_loopback_is_refused_before_a_socket_is_opened() {
        use qip_transport::http::require_loopback_egress;
        for admitted in ["http://127.0.0.1:9105", "http://127.0.0.1:9105/v1"] {
            assert!(
                require_loopback_egress(admitted).is_ok(),
                "premise: {admitted} is the loopback proxy and must be admitted"
            );
        }
        for (refused, expected) in [
            ("https://api.frankfurter.dev", "never at the vendor"),
            ("http://10.0.0.5:9105", "loopback"),
            ("http://api.frankfurter.dev:80/v1", "loopback"),
            ("http://127.0.0.1.evil.example:9105", "loopback"),
            ("http://localhost:9105", "loopback"),
            ("http://LOCALHOST:9105/v1", "loopback"),
            ("http://[::1]:9105", "loopback"),
            ("http://127.0.0.1", "names no port"),
            ("http://127.0.0.1:9105@evil.example/", "userinfo"),
            ("http://evil.example@127.0.0.1:9105/", "userinfo"),
            ("ftp://127.0.0.1:9105", "absolute http://"),
            ("127.0.0.1:9105", "absolute http://"),
        ] {
            let error = require_loopback_egress(refused)
                .expect_err(&format!("{refused} was admitted as a connector address"));
            assert!(
                error.message().contains(expected),
                "the refusal of {refused} does not say `{expected}`: {}",
                error.message()
            );
        }
        // And `open` itself, which a root may reach without a parser in
        // front of it. A host nothing here resolves, so a transport built
        // for it would fail on the probe with a message naming no loopback.
        let error = ConnectorFeed::open(
            FrankfurterRatesConnector::SOURCE_ID,
            "http://vendor.invalid:9105",
            7,
            instant("2026-08-27T00:00:00Z"),
        )
        .expect_err("a connector was opened against a host off the instance");
        assert!(
            error.message().contains("loopback"),
            "open's refusal is not the loopback gate's: {}",
            error.message()
        );
    }

    #[test]
    fn the_bridge_carries_the_callers_instant_into_the_runtimes_shutdown_and_checkpoint() {
        let opened = instant("2026-08-27T00:00:00Z");
        let closed = instant("2026-08-27T06:00:00Z");
        assert_ne!(
            opened, closed,
            "the two instants must differ, or forwarding the wrong one would still pass"
        );

        let mut manifest =
            FrankfurterRatesConnector::shipped_manifest().expect("the shipped manifest parses");
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let health_path = manifest.endpoint.health_path().to_string();
        let transport = Box::new(SourceEmulator::serving(
            health_path,
            r#"{"amount":1.0,"base":"EUR","date":"2026-08-24","rates":{"USD":1.0827}}"#,
        ));
        let shut_down_at = Arc::new(Mutex::new(None));
        let connector = Box::new(ShutdownSpy {
            manifest: manifest.clone(),
            shut_down_at: shut_down_at.clone(),
        });

        let mut feed = ConnectorFeed::over_transport(connector, manifest, transport, 7, opened)
            .expect("the emulator answers the health probe");

        // Premise: nothing has been shut down yet, so the assertion below is
        // this call's doing and not the constructor's.
        assert_eq!(ShutdownSpy::read(&shut_down_at), None);

        feed.shutdown(closed).expect("the spy cannot fail to stop");
        assert_eq!(
            ShutdownSpy::read(&shut_down_at),
            Some(closed),
            "shutdown must reach the connector at the instant the caller gave"
        );

        let checkpoint = feed.checkpoint(closed);
        assert_eq!(
            checkpoint.taken_at, closed,
            "a checkpoint stamped with anything but the caller's instant would resume from a \
             position nobody asked for"
        );
        assert_eq!(checkpoint.source_id, "frankfurter-ecb-reference-rates");
    }

    /// A store whose writes fail on demand — a full disk, a revoked mount.
    #[derive(Debug)]
    struct FailingStore {
        inner: qip_storage::MemoryKeyValueStore,
        failing: Arc<std::sync::atomic::AtomicBool>,
    }

    impl qip_core::kv::KeyValueStore for FailingStore {
        fn get(&self, key: &str) -> Result<Option<serde_json::Value>> {
            self.inner.get(key)
        }

        fn put(&self, key: &str, value: serde_json::Value) -> Result<()> {
            if self.failing.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(Error::io("no space left on device"));
            }
            self.inner.put(key, value)
        }

        fn delete(&self, key: &str) -> Result<bool> {
            self.inner.delete(key)
        }

        fn keys_with_prefix(&self, prefix: &str) -> Result<Vec<String>> {
            self.inner.keys_with_prefix(prefix)
        }

        fn len(&self) -> Result<usize> {
            self.inner.len()
        }
    }

    /// The Frankfurter feed over the emulator, journaled to `store`.
    fn journaled_frankfurter(
        store: Arc<dyn qip_core::kv::KeyValueStore>,
        opened: Timestamp,
    ) -> ConnectorFeed {
        journaled_frankfurter_serving(
            store,
            opened,
            r#"{"amount":1.0,"base":"EUR","date":"2026-08-26","rates":{"GBP":0.85898,"JPY":181.59,"USD":1.1622}}"#,
        )
    }

    /// The same feed serving `table`, so a test can choose what the body holds.
    fn journaled_frankfurter_serving(
        store: Arc<dyn qip_core::kv::KeyValueStore>,
        opened: Timestamp,
        table: &str,
    ) -> ConnectorFeed {
        journaled_frankfurter_serving_with(store, opened, table, None)
    }

    /// As [`journaled_frankfurter_serving`], the source sending `etag` with
    /// its answer where one is given.
    fn journaled_frankfurter_serving_with(
        store: Arc<dyn qip_core::kv::KeyValueStore>,
        opened: Timestamp,
        table: &str,
        etag: Option<&str>,
    ) -> ConnectorFeed {
        let mut manifest =
            FrankfurterRatesConnector::shipped_manifest().expect("the shipped manifest parses");
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let mut answer = crate::connector::emulator::RecordedAnswer::json(200, table);
        if let Some(etag) = etag {
            answer = answer.with_etag(etag);
        }
        let transport = Box::new(SourceEmulator::new(vec![
            crate::connector::emulator::RecordedExchange::always(
                manifest.endpoint.path.clone(),
                answer,
            ),
        ]));
        let connector = Box::new(
            FrankfurterRatesConnector::new(manifest.clone()).expect("the connector builds"),
        );
        let mut feed = ConnectorFeed::over_transport(connector, manifest, transport, 7, opened)
            .expect("the emulator answers the health probe");
        feed.journal_to(store)
            .expect("a journal opens on an empty store");
        feed
    }

    /// R12-DATA-8013: a feed told its entitlement records a version-2
    /// manifest for each accepted fetch — the hash of the served bytes, the
    /// parser lineage, a re-fetch instruction and a freshness bound after the
    /// retrieval — and a feed told nothing records none (a guessed licence
    /// would be a right nobody granted). Mutation: delete the
    /// `pending_manifests.push_back` — the first assertion fails.
    #[test]
    fn a_feed_with_an_entitlement_records_a_version_two_manifest_for_each_accepted_fetch() {
        let opened = instant("2026-08-27T00:00:00Z");
        let table = r#"{"amount":1.0,"base":"EUR","date":"2026-08-26","rates":{"GBP":0.85898,"JPY":181.59,"USD":1.1622}}"#;
        let store: Arc<dyn qip_core::kv::KeyValueStore> =
            Arc::new(qip_storage::MemoryKeyValueStore::default());
        let mut feed = journaled_frankfurter_serving(store.clone(), opened, table)
            .with_document_manifests(
                "ecb-reference-rates",
                qip_contracts::governance::Usage::Research,
            );
        feed.poll_referencing(opened, &mut |_| Ok(()))
            .expect("the poll delivers");
        let manifests = feed.drain_document_manifests();
        assert_eq!(manifests.len(), 1, "one accepted fetch, one manifest");
        let manifest = &manifests[0];
        assert_eq!(
            manifest.sha256(),
            qip_core::hash::sha256_hex(table.as_bytes())
        );
        assert_eq!(manifest.schema_version(), 2);
        assert!(manifest.records_the_full_descriptor());
        let v2 = manifest.v2().expect("version two");
        assert!(!v2.parser().0.is_empty() && !v2.parser().1.is_empty());
        assert!(v2.fresh_until() > manifest.retrieved_at());
        assert_eq!(feed.manifest_failures(), 0);

        // The exact values the ruling of 2026-11-29 states for a connector
        // payload. The readers showed each could be falsified with this test
        // green, because it asserted only "non-empty" and "after".
        let shipped =
            FrankfurterRatesConnector::shipped_manifest().expect("the shipped manifest parses");
        assert_eq!(manifest.source(), shipped.source_id);
        assert_eq!(manifest.retrieved_at(), opened);
        // Freshness: retrieval time plus the source's own SLA.
        assert!(
            shipped.freshness_sla_ms > 1,
            "premise: an SLA longer than 1 ms"
        );
        let fresh_until =
            opened.saturating_add(qip_core::Duration::from_millis(shipped.freshness_sla_ms));
        assert_eq!(v2.fresh_until(), fresh_until);
        // Entitlement: the dataset and usage the feed was told, lapsing with
        // the bytes.
        assert_eq!(
            v2.entitlement(),
            &qip_contracts::governance::Entitlement::Granted {
                dataset: "ecb-reference-rates".to_string(),
                usage: qip_contracts::governance::Usage::Research,
                expires_at: fresh_until,
            }
        );
        // Parser lineage: the adapter's name and the schema version it read.
        let lineage = crate::connector::evidence::ParserLineage::of(&shipped);
        assert_eq!(
            v2.parser(),
            (lineage.parser.as_str(), lineage.parser_version.as_str())
        );
        assert_ne!(v2.parser().0, v2.parser().1);
        // Cursor and re-fetch: the runtime's resume position, and a resume
        // from it rather than a re-read of the locator.
        let cursor = v2.cursor().expect("the fetch left a resume position");
        assert!(!cursor.trim().is_empty());
        assert_eq!(v2.refetch(), &qip_financial::manifest::Refetch::FromCursor);
        // No version tag was served, so none is recorded.
        assert_eq!(v2.etag(), None);

        let mut bare = journaled_frankfurter_serving(
            Arc::new(qip_storage::MemoryKeyValueStore::default()),
            opened,
            table,
        );
        bare.poll_referencing(opened, &mut |_| Ok(()))
            .expect("the poll delivers");
        assert!(bare.drain_document_manifests().is_empty());
    }

    /// R12-DATA-8013: a fetch whose manifest cannot be built is refused, not
    /// ingested. Until 2026-12-04 the failure was counted in a field nothing
    /// read and the records were released, so "every ingested payload carries
    /// a manifest" failed on exactly the fetches whose descriptor was wrong.
    ///
    /// The refusal is a backstop, and the test drives it with an input the
    /// shipped paths cannot produce: a blank version tag. The HTTP transport
    /// reads a blank `etag` header as no tag, and the registry refuses a
    /// manifest with no freshness bound, so on a real fetch the manifest
    /// builds. The emulator hands the blank tag through as a transport that
    /// did not filter it would.
    /// Mutation: on the manifest error, count it and carry on with `None` —
    /// the poll returns `Ok` and the `expect_err` panics.
    #[test]
    fn a_fetch_whose_manifest_cannot_be_built_is_refused_and_references_nothing() {
        let opened = instant("2026-08-27T00:00:00Z");
        let table = r#"{"amount":1.0,"base":"EUR","date":"2026-08-26","rates":{"GBP":0.85898,"JPY":181.59,"USD":1.1622}}"#;
        let serving = |etag: Option<&str>| {
            let store: Arc<dyn qip_core::kv::KeyValueStore> =
                Arc::new(qip_storage::MemoryKeyValueStore::default());
            let mut feed = journaled_frankfurter_serving_with(store, opened, table, etag)
                .with_document_manifests(
                    "ecb-reference-rates",
                    qip_contracts::governance::Usage::Research,
                );
            let mut referenced = 0usize;
            let polled = feed.poll_referencing(opened, &mut |_| {
                referenced += 1;
                Ok(())
            });
            (polled, referenced, feed)
        };

        // Premise: the same fetch under a real version tag delivers, is
        // referenced once and leaves one manifest carrying the tag.
        let (polled, referenced, mut feed) = serving(Some("W/\"v7\""));
        assert!(!polled.expect("premise: the fetch delivers").is_empty());
        assert_eq!(referenced, 1);
        let manifests = feed.drain_document_manifests();
        assert_eq!(manifests.len(), 1);
        assert_eq!(manifests[0].v2().and_then(|v2| v2.etag()), Some("W/\"v7\""));

        let (polled, referenced, mut feed) = serving(Some(" "));
        let refusal = polled.expect_err("a fetch with no manifest was ingested");
        assert!(
            refusal
                .message()
                .contains("no source manifest could be built")
                && refusal.message().contains("etag"),
            "the refusal does not say why: {refusal}"
        );
        assert_eq!(
            referenced, 0,
            "a refused fetch was referenced in the ledger"
        );
        assert!(feed.drain_document_manifests().is_empty());
        assert_eq!(feed.manifest_failures(), 1);
    }

    /// R12-EVID-1200. Each released record is paired with the id of the claim
    /// the runtime checked for it, in order, so a root can act on the world
    /// fabric's verdict about exactly that record. Mutation: reverse the
    /// `evidence_ids` before the `zip` — the pairing is wrong and the id
    /// comparison fails.
    #[test]
    fn each_released_record_is_paired_with_the_id_of_its_own_evidence_claim() {
        let opened = instant("2026-08-27T00:00:00Z");
        let table = r#"{"amount":1.0,"base":"EUR","date":"2026-08-26","rates":{"GBP":0.85898,"JPY":181.59,"USD":1.1622}}"#;
        let store: Arc<dyn qip_core::kv::KeyValueStore> =
            Arc::new(qip_storage::MemoryKeyValueStore::default());
        let mut feed = journaled_frankfurter_serving(store, opened, table);

        let identified = feed
            .poll_referencing_identified(opened, &mut |_| Ok(()))
            .expect("the poll delivers");
        let evidence = feed.drain_evidence();

        assert_eq!(identified.len(), 3, "premise: three rates were released");
        assert_eq!(evidence.len(), 3, "premise: each has a checked claim");
        let ids: Vec<&str> = identified.iter().map(|(_, id)| id.as_str()).collect();
        let claimed: Vec<&str> = evidence.iter().map(|c| c.record.id.as_str()).collect();
        assert_eq!(ids, claimed);
        // Distinct per record, and each claim names its own record's series.
        let distinct: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(distinct.len(), 3);
        for ((record, _), checked) in identified.iter().zip(&evidence) {
            let subject = record
                .subject_id()
                .expect("premise: a rate record names its series");
            assert!(
                checked.record.statement.contains(subject),
                "{} does not mention {subject}",
                checked.record.statement
            );
        }
    }

    /// The raw payload is discarded once distilled (EVID-020). A canary
    /// string rides in a field of the served body that the connector does not
    /// keep; after a full poll nothing durable or delivered may contain it:
    /// not the journal, not a released record, not the digest the platform
    /// references. The digest's hash still proves the canary was in the
    /// bytes that were read; without that half the test would pass for a
    /// source that never carried the canary at all.
    ///
    /// Mutated by adding a `body: String` field to `FetchDigest` and filling
    /// it with the fetched text; the serialised digest then contains the
    /// canary and the test fails at the digest assertion; restored.
    #[test]
    fn a_canary_in_the_fetched_body_is_found_in_no_digest_record_or_journal_after_the_poll() {
        const CANARY: &str = "CANARY-9f3b1c7e-not-for-retention";
        let opened = instant("2026-08-27T00:00:00Z");
        let table = format!(
            r#"{{"amount":1.0,"base":"EUR","date":"2026-08-26","note":"{CANARY}","rates":{{"GBP":0.85898,"JPY":181.59,"USD":1.1622}}}}"#
        );
        let store: Arc<dyn qip_core::kv::KeyValueStore> =
            Arc::new(qip_storage::MemoryKeyValueStore::default());
        let mut feed = journaled_frankfurter_serving(store.clone(), opened, &table);

        let mut digests = Vec::new();
        let records = feed
            .poll_referencing(opened, &mut |digest| {
                digests.push(digest.clone());
                Ok(())
            })
            .expect("the poll delivers");

        assert_eq!(
            records.len(),
            3,
            "premise: the table was read and distilled"
        );
        assert_eq!(digests.len(), 1, "premise: one fetch was digested");
        assert_eq!(
            digests[0].sha256(),
            qip_core::hash::sha256_hex(table.as_bytes()),
            "premise: the hash covers the bytes that carried the canary"
        );
        let digest_json = serde_json::to_string(&digests[0]).expect("a digest serialises");
        assert!(
            !digest_json.contains(CANARY),
            "the digest retained the body"
        );
        assert!(!format!("{:?}", digests[0]).contains(CANARY));
        assert!(
            !format!("{records:?}").contains(CANARY),
            "a record carried the body"
        );
        let keys = store.keys_with_prefix("").expect("the store lists");
        assert!(!keys.is_empty(), "premise: the journal wrote something");
        for key in keys {
            let value = store.get(&key).expect("reads").expect("listed key exists");
            assert!(
                !value.to_string().contains(CANARY),
                "the journal key {key} retained the body"
            );
        }
    }

    /// R12-DATA-2014, past the digest and the journal to the three durable
    /// artefacts a poll hands on: the tick lake on the production poll path
    /// (`captured_of` builds each `CapturedMarketEvent` from the released
    /// envelope), the knowledge packs the deep brain persists (a pack may
    /// carry free text, `PackBody::Summary`), and the checked evidence
    /// `drain_evidence` hands up to the world fabric. The canary rides in a
    /// field of the ticker object no decoder reads, so the body reaches the
    /// connector — the premises prove it was served, released, captured and
    /// drained — and must survive in none of them.
    ///
    /// The poll runs twice, once with the lake granted `canonical` and once
    /// with `canonical+raw`. Under the second the lake would keep each
    /// event's raw bytes if it were handed them; ADR 0416 keeps a
    /// connector's payload out of the raw slot, so the lake holds the
    /// payload's hash and not its bytes. The hash is asserted present in
    /// both modes, so the hash-only rule R12-DATA-1039 asks of the
    /// connector path is exercised rather than vacuously met.
    ///
    /// Mutated four ways, each restored byte for byte: `captured_of`'s
    /// `canonical` built as the record plus the lossy raw bytes fails
    /// 'the tick lake retained the body'; the runtime's `evidence_of` call
    /// given the event body as its `cause` fails 'the evidence handed on
    /// carried the body'; the runtime's pack id built with the body's
    /// excerpt fails 'a knowledge pack retained the body'; and `captured_of`
    /// handing the payload's bytes to the lake again fails, under
    /// `canonical+raw` only, 'the tick lake sealed a raw slot for a
    /// connector payload (raw right true)'. `captured_of` given no hash
    /// fails 'the lake did not keep the payload's hash (raw right false)'.
    #[test]
    fn a_canary_in_a_market_body_reaches_no_tick_lake_evidence_or_knowledge_pack_the_poll_hands_on()
    {
        use crate::connectors::CoinbaseTickerConnector;
        use qip_storage::BlobStore;
        use qip_storage::tick_capture::{RetentionRight, TickLakeWriter};

        const CANARY: &str = "CANARY-41d7e0a2-not-for-retention";
        for raw in [false, true] {
            let opened = instant("2026-08-27T00:00:00Z");
            let body = format!(
                r#"{{"ask":"64231.55","bid":"64230.11","volume":"9184.4","trade_id":712553481,"price":"64230.99","size":"0.0018","time":"2026-08-26T23:59:59Z","note":"{CANARY}"}}"#
            );
            let mut manifest =
                CoinbaseTickerConnector::shipped_manifest().expect("the shipped manifest parses");
            manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
            let entitlement = format!("{:?}", manifest.licensing).to_ascii_lowercase();
            let lake = Arc::new(qip_storage::MemoryBlobStore::new());
            let writer = TickLakeWriter::new(
                lake.clone(),
                BTreeMap::from([(
                    entitlement,
                    RetentionRight {
                        canonical: true,
                        raw,
                    },
                )]),
                512,
                4_096,
            )
            .expect("the lake writer opens");
            let connector = CoinbaseTickerConnector::new(
                manifest.clone(),
                "BTC-USD",
                ObjectId::from_string("BTC-USD"),
                CoinbaseTickerConnector::VENUE,
            )
            .expect("the connector builds");
            let transport = Box::new(SourceEmulator::serving(
                manifest.endpoint.path.clone(),
                body.clone(),
            ));
            let mut feed =
                ConnectorFeed::over_transport(Box::new(connector), manifest, transport, 7, opened)
                    .expect("the emulator answers the health probe")
                    .with_tick_lake(writer);

            let records = feed
                .poll_referencing(opened, &mut |_| Ok(()))
                .expect("the poll delivers");
            assert!(
                body.contains(CANARY),
                "premise: the served body carries the canary"
            );
            assert!(
                !records.is_empty(),
                "premise: the ticker was read and released"
            );
            assert!(
                !format!("{records:?}").contains(CANARY),
                "a record carried the body"
            );

            let evidence = feed.drain_evidence();
            assert_eq!(
                evidence.len(),
                records.len(),
                "premise: every released record handed its evidence on"
            );
            assert!(
                !format!("{evidence:?}").contains(CANARY)
                    && !serde_json::to_string(&evidence)
                        .expect("evidence serialises")
                        .contains(CANARY),
                "the evidence handed on carried the body"
            );

            let packs = feed.drain_knowledge_packs();
            assert!(
                !packs.is_empty(),
                "premise: the poll produced a knowledge pack"
            );
            for (pack, _) in &packs {
                let encoded = pack.encode().expect("a pack encodes");
                assert!(
                    !String::from_utf8_lossy(&encoded).contains(CANARY)
                        && !format!("{pack:?}").contains(CANARY),
                    "a knowledge pack retained the body"
                );
            }

            let sealed = feed.flush_tick_lake().expect("the lake seals");
            assert_eq!(
                feed.tick_lake_failures().0,
                0,
                "premise: every capture was accepted"
            );
            assert!(
                !sealed.is_empty(),
                "premise: the released ticker was sealed into the lake"
            );
            let served: serde_json::Value =
                serde_json::from_str(&body).expect("the served body parses");
            let payload_sha256 = qip_core::sha256_hex(
                &serde_json::to_vec(&served).expect("the served payload encodes"),
            );
            for segment in &sealed {
                assert!(
                    segment.raw_key.is_none(),
                    "the tick lake sealed a raw slot for a connector payload (raw right {raw})"
                );
                let events = qip_storage::lake::Lake::new(lake.as_ref())
                    .read_market_segment(segment)
                    .expect("the segment reads back");
                assert!(
                    !events.is_empty()
                        && events
                            .iter()
                            .all(|event| event.raw_sha256.as_deref()
                                == Some(payload_sha256.as_str())),
                    "the lake did not keep the payload's hash (raw right {raw})"
                );
            }
            let blobs = lake.list("").expect("the lake lists");
            assert!(
                !blobs.is_empty(),
                "premise: the lake holds the sealed segment"
            );
            for key in blobs {
                let bytes = lake.get(&key).expect("reads").expect("listed key exists");
                assert!(
                    !String::from_utf8_lossy(&bytes).contains(CANARY),
                    "the tick lake retained the body under {key}"
                );
            }
        }
    }

    /// A journal that cannot be written leaves the connector where it stood,
    /// exactly as a refused reference does: the reference hook accepted, the
    /// runtime had advanced its cursor and dedup window, and until
    /// 2026-09-12 the journal's failure propagated with both left moved —
    /// the records were neither delivered nor re-fetchable, because the
    /// next poll resumed past them and dropped the re-served table as
    /// duplicates. Now the poll unwinds, and once the store writes again the
    /// next poll re-fetches and delivers the same table.
    ///
    /// Mutated by deleting the `self.runtime.unwind(before)` call in the
    /// `record_and_commit` failure arm — confirmed the cursor then moves on
    /// the failure and the re-fetch delivers nothing, failing both halves,
    /// then restored.
    #[test]
    fn a_journal_that_cannot_be_written_leaves_the_checkpoint_where_it_was_and_the_next_poll_refetches()
     {
        let opened = instant("2026-08-27T00:00:00Z");
        let failing = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let store: Arc<dyn qip_core::kv::KeyValueStore> = Arc::new(FailingStore {
            inner: qip_storage::MemoryKeyValueStore::default(),
            failing: failing.clone(),
        });
        let mut feed = journaled_frankfurter(store, opened);
        let before = feed.checkpoint(opened);
        assert!(feed.runtime.dedup().is_empty(), "premise: nothing seen yet");

        // The disk fills between the health probe and the first poll. The
        // platform's hook accepts — the reference is on its ledger — and the
        // journal cannot be written.
        failing.store(true, std::sync::atomic::Ordering::SeqCst);
        let mut referenced = 0usize;
        let failure = feed
            .poll_referencing(opened, &mut |_| {
                referenced += 1;
                Ok(())
            })
            .expect_err("a poll whose journal could not be written released its records");
        assert_eq!(
            referenced, 1,
            "premise: the platform accepted the reference"
        );
        assert!(
            failure.message().contains("no space left"),
            "the failure returned is not the store's: {failure}"
        );
        assert_eq!(
            feed.checkpoint(opened).cursor,
            before.cursor,
            "a journal failure moved the cursor past records nobody received"
        );
        assert!(
            feed.runtime.dedup().is_empty(),
            "a journal failure left the records in the dedup window, so the re-fetch would drop \
             them as duplicates"
        );

        // The store writes again; the next poll re-fetches and delivers.
        failing.store(false, std::sync::atomic::Ordering::SeqCst);
        let later = opened.saturating_add(qip_core::Duration::from_secs(1));
        let records = feed
            .poll_referencing(later, &mut |_| Ok(()))
            .expect("the re-fetch delivers");
        assert_eq!(
            records.len(),
            3,
            "the three rates were re-fetched and released"
        );
        assert_ne!(feed.checkpoint(later).cursor, before.cursor);
        assert_eq!(feed.ledger().map(|ledger| ledger.polls), Some(1));
    }

    /// A store that refuses any write whose value carries a resume position
    /// — the shape of a failure that lands on the journal's one write, and
    /// the shape that tells one write from two: under a two-key layout the
    /// ledger's own value carries no position, so its write goes through and
    /// only the checkpoint's is refused, which is exactly the partial state
    /// the single key exists to make impossible.
    #[derive(Debug)]
    struct PositionRefusingStore {
        inner: qip_storage::MemoryKeyValueStore,
        refusing: Arc<std::sync::atomic::AtomicBool>,
    }

    impl qip_core::kv::KeyValueStore for PositionRefusingStore {
        fn get(&self, key: &str) -> Result<Option<serde_json::Value>> {
            self.inner.get(key)
        }

        fn put(&self, key: &str, value: serde_json::Value) -> Result<()> {
            let carries_position = value.to_string().contains("\"cursor\"");
            if carries_position && self.refusing.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(Error::io(format!("no space left on device for {key}")));
            }
            self.inner.put(key, value)
        }

        fn delete(&self, key: &str) -> Result<bool> {
            self.inner.delete(key)
        }

        fn keys_with_prefix(&self, prefix: &str) -> Result<Vec<String>> {
            self.inner.keys_with_prefix(prefix)
        }

        fn len(&self) -> Result<usize> {
            self.inner.len()
        }
    }

    /// The durable record for one source, read back the way the journal
    /// stores it: the ledger and the position beside it, under one key.
    fn stored(
        store: &Arc<dyn qip_core::kv::KeyValueStore>,
        source: &str,
    ) -> Option<(StreamLedger, Option<Checkpoint>)> {
        use qip_core::kv::KeyValueStoreExt;
        #[derive(serde::Deserialize)]
        struct Stored {
            ledger: StreamLedger,
            #[serde(default)]
            checkpoint: Option<Checkpoint>,
        }
        store
            .get_as::<Stored>(&format!("{}/{source}/journal", StreamJournal::NAMESPACE))
            .expect("the store reads")
            .map(|stored| (stored.ledger, stored.checkpoint))
    }

    /// A journal write that fails after the poll leaves the store where the
    /// last successful poll put it — ledger and position together — and a
    /// process restarted over that store bills the re-fetch once. Until
    /// 2026-09-12 the ledger and the checkpoint were two keys and two
    /// writes, ledger first, and the gap between them was documented as
    /// lasting one poll and healing on the next write. It healed only if the
    /// process lived: the failure propagates out of `poll_referencing`, the
    /// deep brain exits on it, and the restart loaded a ledger already
    /// counting the poll, resumed from the older checkpoint, re-fetched the
    /// same table and billed it a second time — permanently one high. The
    /// store here refuses any value carrying a position and adopts one
    /// carrying none, which is exactly the write a two-key layout would
    /// have split: under that layout the durable ledger reads `polls == 2`
    /// after the failure, under one key it reads `polls == 1`, and a
    /// restart over the two-key store would then have billed a third.
    ///
    /// Mutated by writing the value twice in `record_and_commit` — first
    /// `StoredJournalRef { ledger: &next, checkpoint: None }`, then whole —
    /// which is the two-key layout's failure shape under one key: the
    /// ledger-only write carries no position, so the store adopts it and
    /// refuses the whole one. Confirmed the durable ledger then counts the
    /// failed poll — `durable.polls` reads `2` against the `1` asserted at
    /// the first assertion that reads the store after the failure — and
    /// the test fails there, before the restart is reached; restored. A
    /// note here used to describe a first write carrying the *previous*
    /// position; that write carries a position, this store refuses it, and
    /// the mutation cannot fire — the note was wrong, not the assertion.
    /// The mutation must land in `record_and_commit` and not in `open`,
    /// whose session write has the same two-line shape and is not what
    /// the failed poll goes through.
    #[test]
    fn a_journal_write_that_fails_after_the_poll_bills_the_refetch_once_even_across_a_restart() {
        let opened = instant("2026-08-27T00:00:00Z");
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let store: Arc<dyn qip_core::kv::KeyValueStore> = Arc::new(PositionRefusingStore {
            inner: qip_storage::MemoryKeyValueStore::default(),
            refusing: refusing.clone(),
        });
        let mut feed = journaled_frankfurter(store.clone(), opened);
        let source = feed.descriptor().name;

        // Premise: a healthy poll writes the ledger and the position as one
        // value, and the position is what the store below will refuse.
        let records = feed
            .poll_referencing(opened, &mut |_| Ok(()))
            .expect("the first poll delivers");
        assert_eq!(records.len(), 3, "the three rates were delivered");
        let (ledger, position) = stored(&store, &source).expect("the first poll was journaled");
        assert_eq!((ledger.sessions, ledger.polls), (1, 1));
        let position = position.expect("premise: the healthy write carried a position");
        assert_eq!(position.cursor, feed.checkpoint(opened).cursor);

        // The disk fills. The next poll — the emulator serves the one fixed
        // body again, so it is the same table re-served, every row a
        // duplicate of the first delivery — is fetched, referenced and
        // then cannot be journaled.
        refusing.store(true, std::sync::atomic::Ordering::SeqCst);
        let later = opened.saturating_add(qip_core::Duration::from_hours(1));
        let failure = feed
            .poll_referencing(later, &mut |_| Ok(()))
            .expect_err("a poll whose journal could not be written released its records");
        assert!(
            failure.message().contains("no space left"),
            "the failure returned is not the store's: {failure}"
        );
        assert_eq!(
            feed.ledger().map(|ledger| ledger.polls),
            Some(1),
            "the in-memory ledger counted a poll that was unwound"
        );
        let (durable, durable_position) =
            stored(&store, &source).expect("the earlier value is still there");
        assert_eq!(
            durable.polls, 1,
            "a failed write left the durable ledger counting a poll the position does not \
             cover — the two-key layout's gap"
        );
        assert_eq!(
            durable_position
                .as_ref()
                .map(|checkpoint| &checkpoint.cursor),
            Some(&position.cursor),
            "a failed write moved the durable position"
        );

        // The process exits on the failure and a new one starts over the
        // same store once it writes again: the restart resumes the position
        // the last successful poll wrote and re-fetches. The emulator serves
        // the same table, so the re-fetch is three redeliveries; what is
        // billed is one more poll, not two.
        drop(feed);
        refusing.store(false, std::sync::atomic::Ordering::SeqCst);
        let mut restarted = journaled_frankfurter(store.clone(), later);
        let (_, resumed) = stored(&store, &source).expect("the restart wrote its session");
        assert_eq!(
            resumed.map(|checkpoint| checkpoint.cursor),
            Some(position.cursor),
            "the restart must carry the last committed position forward at open"
        );
        let redelivered = restarted
            .poll_referencing(later, &mut |_| Ok(()))
            .expect("the re-fetch after the restart delivers");
        assert!(
            redelivered.is_empty(),
            "premise: the restart resumed the window, so the same table is all redeliveries"
        );
        let (after, _) = stored(&store, &source).expect("the re-fetch was journaled");
        assert_eq!(
            (
                after.sessions,
                after.polls,
                after.delivered,
                after.admitted,
                after.duplicates
            ),
            (2, 2, 2, 3, 3),
            "one restart, two successful polls, one table admitted once and recognised once: \
             {after:?}"
        );
        assert_eq!(restarted.ledger().map(|ledger| ledger.polls), Some(2));
    }

    /// A store still holding the two-key layout is refused at open, by the
    /// key's name, rather than read as a stream that never ran. A journal
    /// that opened over it would start at session one with no position,
    /// republish the source's whole window, and report a fresh stream where
    /// an operator had a week of one; and a migration that read the old
    /// ledger could take a ledger one poll ahead of its checkpoint — the
    /// defect the new layout closes — into the new one. Nothing is deployed,
    /// so the refusal names the remedy and no migration is written.
    ///
    /// Mutated by deleting the `legacy_keys` loop in `StreamJournal::open` —
    /// confirmed the open then succeeds over the old keys and this fails,
    /// then restored.
    #[test]
    fn a_store_holding_the_two_key_layout_is_refused_at_open_rather_than_read_as_a_fresh_stream() {
        use qip_core::kv::KeyValueStoreExt;
        let store: Arc<dyn qip_core::kv::KeyValueStore> =
            Arc::new(qip_storage::MemoryKeyValueStore::default());
        let source = "frankfurter-ecb-reference-rates";
        // Premise: an empty store opens, so the refusal below is the key's.
        StreamJournal::open(store.clone(), source).expect("an empty store opens");
        for legacy in ["ledger", "checkpoint"] {
            let store: Arc<dyn qip_core::kv::KeyValueStore> =
                Arc::new(qip_storage::MemoryKeyValueStore::default());
            let key = format!("{}/{source}/{legacy}", StreamJournal::NAMESPACE);
            store
                .put_as(
                    &key,
                    &serde_json::json!({"left": "by a session before 2026-09-12"}),
                )
                .expect("the store writes");
            let refusal = StreamJournal::open(store, source)
                .err()
                .unwrap_or_else(|| panic!("a store holding `{key}` was opened as fresh"));
            assert!(
                refusal.message().contains(&key) && refusal.message().contains("clear"),
                "the refusal does not name the key and the remedy: {}",
                refusal.message()
            );
        }
    }

    /// The adapter contract's `poll` refuses on a connector, naming the seam
    /// to use instead, and moves nothing: a fetch released with its digest
    /// accepted by nobody was, until 2026-09-12, what this arm did silently.
    ///
    /// Mutated by restoring the delegating body
    /// (`self.poll_referencing(until, &mut |_| Ok(()))`) — confirmed the
    /// poll then delivers and this fails, then restored.
    #[test]
    fn the_adapter_contracts_poll_refuses_a_connector_rather_than_releasing_an_unreferenced_fetch()
    {
        let opened = instant("2026-08-27T00:00:00Z");
        let store: Arc<dyn qip_core::kv::KeyValueStore> =
            Arc::new(qip_storage::MemoryKeyValueStore::default());
        let mut feed = journaled_frankfurter(store, opened);
        let before = feed.checkpoint(opened);
        let refusal = DataAdapter::poll(&mut feed, opened)
            .expect_err("a connector was polled through the trait and released a fetch");
        assert_eq!(refusal.code(), "denied", "got {refusal:?}");
        assert!(
            refusal.message().contains("poll_referencing"),
            "the refusal does not name the seam to use: {refusal}"
        );
        assert_eq!(feed.checkpoint(opened).cursor, before.cursor);
        assert_eq!(feed.ledger().map(|ledger| ledger.polls), Some(0));
        // And the seam it names still delivers, or the refusal proves nothing.
        assert_eq!(
            feed.poll_referencing(opened, &mut |_| Ok(()))
                .expect("the referencing seam delivers")
                .len(),
            3
        );
    }

    /// A connector whose records carry no subject — a news source, whose
    /// items are about entities — decodes and delivers, and its poll carries
    /// no digest because there is nothing a ledger could key a reference on.
    /// A source that polls for a week and is referenced nowhere is a source
    /// somebody should know about, so the poll says so and the runtime
    /// counts it; until 2026-09-12 neither did.
    #[derive(Debug)]
    struct NewsOnly {
        manifest: SourceManifest,
        item: SensedRecord,
    }

    impl SourceConnector for NewsOnly {
        fn manifest(&self) -> &SourceManifest {
            &self.manifest
        }

        fn decode(&self, _payload: &serde_json::Value, _cursor: &Cursor) -> Result<Vec<RawEvent>> {
            Ok(vec![RawEvent::new(
                "story-1",
                self.item.occurred_at(),
                serde_json::json!({"headline": "a story"}),
            )])
        }

        fn map(&self, _event: &RawEvent, _ingest_time: Timestamp) -> Result<SensedRecord> {
            Ok(self.item.clone())
        }
    }

    /// Mutated by deleting the `report.unreferenced = true` assignment —
    /// confirmed the flag then stays false and this fails, then restored.
    #[test]
    fn a_source_whose_records_carry_no_subject_is_delivered_and_marked_unreferenced() {
        let opened = instant("2026-08-27T00:00:00Z");
        let mut environment = crate::synthetic::SyntheticEnvironment::demo(
            opened,
            crate::synthetic::EnvironmentConfig {
                seed: 7,
                // Loud rather than the default's 0.4 a day, so the story
                // this test needs is narrated inside the hour it runs.
                routine_news_per_day: 200.0,
                ..crate::synthetic::EnvironmentConfig::default()
            },
        );
        let item = environment
            .run_until(opened.saturating_add(qip_core::Duration::from_hours(1)))
            .into_iter()
            .find(|record| matches!(record, SensedRecord::News(_)))
            .expect("premise: the exchange narrated a story");
        assert!(
            item.subject_id().is_none(),
            "premise: a news item names no subject"
        );

        let mut manifest =
            FrankfurterRatesConnector::shipped_manifest().expect("the shipped manifest parses");
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        // The body satisfies the manifest's schema contract — the runtime's
        // schema guard runs before the connector decodes — and the double
        // then decodes it as one story; what is under test is the digest,
        // not the decode.
        let transport = Box::new(SourceEmulator::serving(
            manifest.endpoint.path.clone(),
            r#"{"amount":1.0,"base":"EUR","date":"2026-08-26","rates":{"USD":1.1622}}"#,
        ));
        let connector = Box::new(NewsOnly {
            manifest: manifest.clone(),
            item,
        });
        let mut feed = ConnectorFeed::over_transport(connector, manifest, transport, 7, opened)
            .expect("the emulator answers the health probe");
        let horizon = item_horizon(opened);
        let mut referenced = 0usize;
        let records = feed
            .poll_referencing(horizon, &mut |_| {
                referenced += 1;
                Ok(())
            })
            .expect("a subjectless poll still delivers");
        assert_eq!(records.len(), 1, "the story was delivered");
        assert_eq!(
            referenced, 0,
            "nothing was referenced: no digest, no hook call"
        );
        assert_eq!(
            feed.runtime.stats().unreferenced,
            1,
            "an unreferenced delivery must be counted"
        );
        let report = feed
            .runtime
            .poll(feed.connector.as_mut(), feed.transport.as_mut(), horizon)
            .expect("a second poll");
        assert!(
            report.unreferenced,
            "the report must say the poll was unreferenced"
        );
        assert!(report.digest.is_none());
    }

    /// A horizon a day on, past any publication delay the manifest declares.
    fn item_horizon(opened: Timestamp) -> Timestamp {
        opened.saturating_add(qip_core::Duration::from_days(1))
    }
}
