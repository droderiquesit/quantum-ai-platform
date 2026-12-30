//! Takedowns, corrections and opt-outs: taking a source's evidence back out.
//!
//! Until 2026-12-30 nothing in the running system could do this. A publisher
//! who withdrew permission could be stopped from being read again, and every
//! claim already read from it went on corroborating, contesting and moving
//! decisions, and came back from the log at each restart. The one takedown
//! path in the tree (`qip-web-trust`) worked on a graph no program filled.
//!
//! What a removal does, in this order:
//!
//! 1. derives the evidence fabric again without the source's claims, so what
//!    those claims did to others is undone and not only their names;
//! 2. writes the request to the log, before anything in memory changes;
//! 3. retracts what the source stated in the knowledge graph, drops the
//!    values it supplied, withdraws open claims that cite it, and stops
//!    offering its dataset;
//! 4. for a takedown or an opt-out, refuses the source from then on. A
//!    correction lets the source's new claims in and keeps the old ones out.
//!
//! What it does not do. The log is sealed and hash-chained, so the original
//! records stay in it and are skipped when it is read back; erasing bytes
//! from the record needs its own decision. An average or a feature already
//! computed from many sources keeps the source's share until it is next
//! computed. A news headline in the search index is filed under the kind of
//! publisher and not the feed, so it is not found by this.
//!
//! The request says which source and why, and it is written to a permanent
//! log: it must not name the person who asked.

use crate::platform::Platform;
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_data_finder::operator::NamedOperator;
use qip_events::{AnyEvent, EventBody, EventLog, Topic};
use qip_world_model::evidence::EvidenceRecord;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The variable naming the file of removal requests a central root applies at
/// start-up. One name on every root: each holds its own platform and its own
/// log, and a source removed from one would still be read by the others.
pub const SOURCE_REMOVALS_PATH_VARIABLE: &str = "QIP_SOURCE_REMOVALS_PATH";

/// Origin of an `evidence.removed` record in the log.
pub const EVIDENCE_REMOVED_ORIGIN: &str = "kernel/evidence-removed";

/// The longest reason a request may carry. The log is permanent, so a reason
/// is a sentence and never the letter that asked for the removal.
const REASON_LIMIT: usize = 500;

/// Why a source's evidence is being removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemovalKind {
    /// The content must come out, and the source must not be read again.
    Takedown,
    /// What the source said was wrong. Its earlier claims come out; what it
    /// says from now on is admitted.
    Correction,
    /// The publisher asked not to be used.
    OptOut,
}

impl RemovalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Takedown => "takedown",
            Self::Correction => "correction",
            Self::OptOut => "opt-out",
        }
    }

    /// Whether the source stays refused after its claims are removed.
    pub fn bars_the_source(self) -> bool {
        match self {
            Self::Takedown | Self::OptOut => true,
            Self::Correction => false,
        }
    }
}

/// One operator's instruction to remove a source's evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemovalRequest {
    pub id: String,
    pub kind: RemovalKind,
    /// The source identifier its connector and its claims carry.
    pub source_id: String,
    pub reason: String,
    /// The person or desk accountable for acting on the request.
    pub operator: String,
    pub received_at: Timestamp,
}

impl RemovalRequest {
    fn validate(&self, now: Timestamp) -> Result<()> {
        for (field, value) in [
            ("id", &self.id),
            ("source_id", &self.source_id),
            ("reason", &self.reason),
        ] {
            if value.trim().is_empty() || value.trim() != value {
                return Err(Error::invalid(format!(
                    "removal request `{}`: {field} is blank or padded with spaces; a padded \
                     source would match no claim and remove nothing",
                    self.id
                )));
            }
        }
        if self.reason.chars().count() > REASON_LIMIT {
            return Err(Error::invalid(format!(
                "removal request `{}`: the reason is over {REASON_LIMIT} characters; it is kept \
                 permanently, so state it in a sentence and leave the correspondence out",
                self.id
            )));
        }
        NamedOperator::new(self.operator.as_str())?;
        if self.received_at > now {
            return Err(Error::invalid(format!(
                "removal request `{}` was received at {}, which is after now ({})",
                self.id,
                self.received_at.to_rfc3339(),
                now.to_rfc3339()
            )));
        }
        Ok(())
    }

    /// Whether a claim already on the log falls under this request. Exact
    /// equality: removing `feed-a` must not remove `feed-ab`.
    pub(crate) fn covers(&self, record: &EvidenceRecord) -> bool {
        record.source_identity == self.source_id
    }
}

/// The log's record that a removal was carried out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceRemovedRecord {
    pub request: RemovalRequest,
    /// Journaled claims the removal took out of belief.
    pub claims_removed: usize,
}

impl EventBody for EvidenceRemovedRecord {
    const TOPIC: Topic = Topic::EvidenceRemoved;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("evidence-removed/{}", self.request.id))
    }
}

pub(crate) fn decode(frame: &AnyEvent) -> Result<EvidenceRemovedRecord> {
    let envelope = qip_streaming::envelope::StreamEnvelope::from_frame(frame)?;
    Ok(envelope.decode::<EvidenceRemovedRecord>()?.body)
}

/// The removals in force.
#[derive(Clone, Debug, Default)]
pub(crate) struct SourceRemovals {
    requests: BTreeMap<String, RemovalRequest>,
    /// Claims a correction took out. The source may speak again, and a
    /// re-poll that served the same wrong record must not bring it back.
    corrected: BTreeSet<String>,
}

impl SourceRemovals {
    /// Read the removals back from the log, in the order they were made.
    pub(crate) fn from_log(log: &EventLog) -> Result<Self> {
        let mut removals = Self::default();
        let mut held: Vec<EvidenceRecord> = Vec::new();
        for frame in log.events() {
            match frame.topic {
                Topic::EvidenceAdmitted => {
                    let envelope = qip_streaming::envelope::StreamEnvelope::from_frame(frame)?;
                    held.push(
                        envelope
                            .decode::<crate::evidence_intake::EvidenceAdmittedRecord>()?
                            .body
                            .claim
                            .record,
                    );
                }
                Topic::EvidenceRemoved => {
                    let request = decode(frame)?.request;
                    let (gone, kept) = held.into_iter().partition(|record| request.covers(record));
                    held = kept;
                    let gone: Vec<EvidenceRecord> = gone;
                    removals.record(request, gone.into_iter().map(|record| record.id));
                }
                _ => {}
            }
        }
        Ok(removals)
    }

    fn record(&mut self, request: RemovalRequest, claims: impl Iterator<Item = String>) {
        // A barred source is refused whole, so only a correction needs the
        // claims by name.
        if !request.kind.bars_the_source() {
            self.corrected.extend(claims);
        }
        self.requests.insert(request.id.clone(), request);
    }

    /// Refuse a source a takedown or an opt-out covers.
    pub(crate) fn admits(&self, source_id: &str) -> Result<()> {
        match self
            .requests
            .values()
            .find(|request| request.kind.bars_the_source() && request.source_id == source_id)
        {
            Some(request) => Err(Error::denied(format!(
                "source `{source_id}` was removed by {} request `{}`; it is not read and nothing \
                 from it is admitted",
                request.kind.as_str(),
                request.id
            ))),
            None => Ok(()),
        }
    }

    /// [`Self::admits`], and refuse a claim a correction already took out.
    pub(crate) fn admits_claim(&self, record: &EvidenceRecord) -> Result<()> {
        self.admits(&record.source_identity)?;
        if self.corrected.contains(&record.id) {
            return Err(Error::denied(format!(
                "claim `{}` was removed as wrong; the source's corrected statement is a new claim",
                record.id
            )));
        }
        Ok(())
    }
}

/// What carrying out a request changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvidenceRemoval {
    /// The log already held this request, so nothing was done.
    pub already_applied: bool,
    pub claims_removed: usize,
    pub world: qip_world_model::world::SourceRemoved,
    /// Open claims withdrawn because they cited the source.
    pub hypotheses_withdrawn: Vec<String>,
}

/// Read a file of removal requests: a JSON list, each complete.
pub fn parse_removal_requests(text: &str) -> Result<Vec<RemovalRequest>> {
    let requests: Vec<RemovalRequest> = serde_json::from_str(text)
        .map_err(|error| Error::invalid(format!("not a list of removal requests: {error}")))?;
    let mut seen = BTreeSet::new();
    for request in &requests {
        if !seen.insert(request.id.as_str()) {
            return Err(Error::invalid(format!(
                "removal request `{}` appears twice; one id is one instruction",
                request.id
            )));
        }
    }
    Ok(requests)
}

impl Platform {
    /// Refuse to go near a source a takedown or an opt-out covers. A root
    /// asks this before it sends a request, because the refusal that follows
    /// a fetch comes after the source has been contacted.
    pub fn refuse_removed_source(&self, source_id: &str) -> Result<()> {
        self.source_removals.admits(source_id)
    }

    /// Carry out one removal request. See the module doc for what that means
    /// and what it leaves.
    ///
    /// Asking again with the same request does nothing. The same id with
    /// different content is refused: the log holds what the first one said,
    /// and a changed instruction is a new request.
    pub fn remove_source_evidence(
        &mut self,
        request: RemovalRequest,
        now: Timestamp,
    ) -> Result<EvidenceRemoval> {
        request.validate(now)?;
        if let Some(applied) = self.source_removals.requests.get(&request.id) {
            if *applied == request {
                return Ok(EvidenceRemoval {
                    already_applied: true,
                    ..EvidenceRemoval::default()
                });
            }
            return Err(Error::invalid(format!(
                "removal request `{}` is already on the log with different content; a sealed \
                 record is not rewritten, so give the changed instruction its own id",
                request.id
            )));
        }
        let (gone, surviving): (Vec<_>, Vec<_>) = self
            .journaled_evidence()?
            .into_iter()
            .partition(|claim| request.covers(&claim.record));
        // Planned first, then logged, then done. A plan that is refused must
        // leave no record of a removal, and a crash after the record leaves a
        // log from which the restart derives the finished state.
        let plan = self
            .world
            .read()
            .plan_source_removal(&request.source_id, surviving)?;
        self.journal_record(
            EvidenceRemovedRecord {
                request: request.clone(),
                claims_removed: gone.len(),
            },
            EVIDENCE_REMOVED_ORIGIN,
            now,
        )?;
        let world = self
            .world
            .update(|world| world.commit_source_removal(plan, now));
        let why = format!(
            "source `{}` removed by {} request `{}`: the claim stood on evidence the platform no \
             longer holds",
            request.source_id,
            request.kind.as_str(),
            request.id
        );
        let hypotheses_withdrawn = self.withdraw_claims_citing(&request.source_id, &why);
        let claims_removed = gone.len();
        self.source_removals.record(
            request.clone(),
            gone.into_iter().map(|claim| claim.record.id),
        );
        if request.kind.bars_the_source() {
            self.withdraw_source(&request.source_id);
            self.stop_offering(&request.source_id, why, now)?;
        }
        Ok(EvidenceRemoval {
            already_applied: false,
            claims_removed,
            world,
            hypotheses_withdrawn,
        })
    }

    /// Carry out every request in `text`, the content of the file
    /// [`SOURCE_REMOVALS_PATH_VARIABLE`] names, and say what was done.
    ///
    /// Every request is checked before the first is carried out, so a file
    /// with one bad entry stops the start with nothing half done.
    pub fn apply_source_removals(&mut self, text: &str, now: Timestamp) -> Result<String> {
        let requests = parse_removal_requests(text)?;
        for request in &requests {
            request.validate(now)?;
        }
        let total = requests.len();
        let (mut applied, mut claims) = (0usize, 0usize);
        for request in requests {
            let outcome = self.remove_source_evidence(request, now)?;
            applied += usize::from(!outcome.already_applied);
            claims += outcome.claims_removed;
        }
        Ok(format!(
            "{total} request(s): {applied} carried out now, {claims} claim(s) removed, {} already \
             on the log",
            total - applied
        ))
    }
}
