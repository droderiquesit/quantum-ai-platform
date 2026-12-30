//! The evidence fabric: where an [`EvidenceRecord`] is checked, linked and
//! weighed before anything believes it (R12-EVID-2031..2038, R12-DATA-2012).
//!
//! Before this module the record type had every §7 field and nothing
//! constructed it; the checks it carried (`check_temporal_consistency`) had
//! no production caller, the corroborate/contradict vectors were never
//! filled, authenticity signals were stored and never read, and a
//! contradiction was something a reasoning engine could represent and
//! nothing on the ingestion path ever created. [`EvidenceFabric::admit`] is
//! the one seam that does all of it, in a fixed order, for every claim:
//!
//! 1. refuse a claim with incomplete provenance;
//! 2. the temporal check against what is held;
//! 3. the geographic check against what is held;
//! 4. authenticity, from evidence *independent of the claim itself* — a
//!    hash is credited only if an independent channel pinned it and it
//!    matches the document the claim was derived from, a TLS domain only if
//!    it is the source's own host, and agreement from other sources only
//!    when they are independent origins; see [`assess_authenticity`] and
//!    [`CORROBORATION_CREDIT`];
//! 5. linking: a claim agreeing with a held claim about the same subject,
//!    attribute and instant from an *independent origin* corroborates it,
//!    one disagreeing contradicts it, and both are kept as competing
//!    hypotheses rather than either being deleted;
//! 6. the provenance graph: claim → document → source, plus the
//!    corroborate/contradict edges.
//!
//! The outcome is an [`EvidenceVerdict`] whose `belief_weight` is what a
//! downstream belief should be moved by — confidence × verified authenticity
//! × the source's track record — and a claim on a physically impossible
//! timeline is marked inadmissible so the ingestion stage can quarantine it.
//!
//! # Bounded
//!
//! Every collection is capped. Claims are evicted oldest first and take
//! their graph edges and hypothesis entries with them; source histories are
//! capped by count and keep the most recently active. A fabric fed for a
//! year holds what it held after its first `capacity` claims.

use crate::evidence::{
    AuthenticitySignal, EvidenceRecord, GeographicConsistency, META_ATTRIBUTE, META_VALUE,
    TemporalConsistency,
};
use crate::signature::{IssuerRegistry, TokenOrigin};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Claims a fabric holds by default before evicting the oldest.
pub const DEFAULT_EVIDENCE_CAPACITY: usize = 4_096;
/// Sources whose track record is kept by default.
pub const DEFAULT_SOURCE_CAPACITY: usize = 512;
/// The authenticity a claim earns with no verifiable signal at all. Not zero:
/// a claim from an admitted source with nothing else is still a claim; it is
/// simply not one to lean on.
pub const UNSIGNED_AUTHENTICITY: f64 = 0.2;
/// Authenticity at or above which a later claim may resolve a contest.
pub const RESOLVING_AUTHENTICITY: f64 = 0.6;
/// Authenticity one independent origin at *another* source adds when it
/// agrees with a claim (R12-EVID-2034).
///
/// Until 2026-10-11 the only signal production evidence carried was a
/// `HashVerified` naming the fetched body, compared against the hash of that
/// same body: it could not fail, so it credited every claim, and production
/// authenticity topped out at 0.5 — below [`RESOLVING_AUTHENTICITY`], so no
/// contest a connector opened could ever resolve and no source could ever
/// be found poisoned by losing one. Agreement from an origin this platform
/// fetched separately, from a source that is not the claimant, is evidence
/// the claimant did not write; two such origins reach the resolving bar
/// from the unsigned floor, one does not.
pub const CORROBORATION_CREDIT: f64 = 0.2;

/// What a document vouched for by a channel independent of its source earns:
/// a SHA-256 pinned by an independent channel, or a detached signature that
/// verified under a key this repository committed (ADR 0508 decision 3). One
/// figure for both, and not a new one: it was the pinned-hash credit before
/// the signature arm existed, and a registered issuer's signature is the
/// same kind of fact — something other than the source vouches for exactly
/// these bytes — so ranking it above or below a pin would be a figure
/// nobody measured.
pub const INDEPENDENTLY_VOUCHED_CREDIT: f64 = 0.3;

/// What an identity registered with a trusted registry earns, and what a TLS
/// domain the committed issuer registry lists earns on top of the host match
/// (ADR 0508 decision 4): the issuer registry is a registry this deployment
/// trusts, so a listing in it is an identity registration and is credited as
/// one.
pub const REGISTERED_IDENTITY_CREDIT: f64 = 0.25;

/// What a TLS domain that is the source's own host earns.
pub const TLS_HOST_CREDIT: f64 = 0.2;
/// Independent corroborating origins credited at most. A third agreeing
/// venue says nothing about authenticity the second did not, and an
/// uncapped credit would let a crowd of admitted sources outvote a pinned
/// hash.
pub const MAX_CORROBORATING_ORIGINS: usize = 2;

/// A node of the provenance graph.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum ProvenanceNode {
    Claim(String),
    /// A belief the platform holds (a NOW variable, a thesis, a world-model
    /// fact), by the id its holder gives it (R12-EVID-2033).
    Belief(String),
    /// A fetched document, by content hash.
    Document(String),
    Source(String),
}

/// An edge of the provenance graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceEdge {
    /// Claim → the document it was extracted from.
    DerivedFrom,
    /// Document → the source that served it.
    PublishedBy,
    /// Claim → the claim it agrees with.
    Corroborates,
    /// Claim → the claim it disagrees with.
    Contradicts,
    /// Belief → a claim the belief rests on.
    RestsOn,
}

/// Claims linked to documents and sources and to each other (R12-EVID-2033).
#[derive(Clone, Debug, Default, Serialize)]
pub struct ProvenanceGraph {
    edges: BTreeSet<(ProvenanceNode, ProvenanceEdge, ProvenanceNode)>,
    /// What each belief was bound to, kept apart from `edges` on purpose:
    /// evicting a claim removes every edge touching it, so a belief whose
    /// evidence aged out would otherwise shrink to the claims that remained
    /// and still walk clean. Binding is the statement of what the belief
    /// rests on; a walk must fail when any of it is gone.
    beliefs: BTreeMap<String, BTreeSet<String>>,
}

/// One source document a belief rests on, with the claim that carries it and
/// the source that served it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct BeliefEvidence {
    pub claim: String,
    /// The fetched document's content hash.
    pub document_hash: String,
    pub source: String,
}

impl ProvenanceGraph {
    fn link(&mut self, from: ProvenanceNode, edge: ProvenanceEdge, to: ProvenanceNode) {
        self.edges.insert((from, edge, to));
    }

    /// Remove every edge touching `claim`, and any document left with no
    /// claim deriving from it.
    fn forget_claim(&mut self, claim: &str) {
        let node = ProvenanceNode::Claim(claim.to_string());
        let documents: Vec<ProvenanceNode> = self
            .edges
            .iter()
            .filter(|(from, edge, _)| *from == node && *edge == ProvenanceEdge::DerivedFrom)
            .map(|(_, _, to)| to.clone())
            .collect();
        self.edges
            .retain(|(from, _, to)| *from != node && *to != node);
        for document in documents {
            let still_used = self
                .edges
                .iter()
                .any(|(_, edge, to)| *edge == ProvenanceEdge::DerivedFrom && *to == document);
            if !still_used {
                self.edges.retain(|(from, _, _)| *from != document);
            }
        }
    }

    /// Edges leaving `node` of kind `edge`.
    pub fn targets(&self, node: &ProvenanceNode, edge: ProvenanceEdge) -> Vec<&ProvenanceNode> {
        self.edges
            .iter()
            .filter(|(from, kind, _)| from == node && *kind == edge)
            .map(|(_, _, to)| to)
            .collect()
    }

    /// Bind `belief` to the claims it rests on. Refuses an empty set and a
    /// claim the graph does not hold: an edge to a claim nobody admitted is
    /// the invented edge the walk exists to rule out. Binding again replaces
    /// the earlier set, because a belief is restated, not accumulated.
    pub fn bind_belief(&mut self, belief: &str, claims: &BTreeSet<String>) -> Result<()> {
        if belief.trim().is_empty() {
            return Err(Error::invalid("a belief is bound under a non-empty id"));
        }
        if claims.is_empty() {
            return Err(Error::invalid(format!(
                "belief `{belief}` rests on no claim; a belief with no evidence is not bound, \
                 it is refused"
            )));
        }
        for claim in claims {
            let held = ProvenanceNode::Claim(claim.clone());
            if self.targets(&held, ProvenanceEdge::DerivedFrom).is_empty() {
                return Err(Error::invalid(format!(
                    "belief `{belief}` names claim `{claim}`, which the fabric does not hold; \
                     admit the evidence first"
                )));
            }
        }
        let from = ProvenanceNode::Belief(belief.to_string());
        self.edges
            .retain(|(f, e, _)| !(*f == from && *e == ProvenanceEdge::RestsOn));
        for claim in claims {
            self.link(
                from.clone(),
                ProvenanceEdge::RestsOn,
                ProvenanceNode::Claim(claim.clone()),
            );
        }
        self.beliefs.insert(belief.to_string(), claims.clone());
        Ok(())
    }

    /// Every bound belief with the claims it was bound to.
    pub fn beliefs(&self) -> impl Iterator<Item = (&str, &BTreeSet<String>)> {
        self.beliefs
            .iter()
            .map(|(belief, claims)| (belief.as_str(), claims))
    }

    /// Walk from a belief to every document hash and source it rests on.
    /// Fails when the belief was never bound, or when any claim it was bound
    /// to has lost its claim, document or source edge (R12-EVID-2033): a
    /// partial chain read as the whole one is an audit that passes on
    /// missing evidence.
    pub fn trace_belief(&self, belief: &str) -> Result<BTreeSet<BeliefEvidence>> {
        let Some(claims) = self.beliefs.get(belief) else {
            return Err(Error::invalid(format!(
                "belief `{belief}` was never bound to evidence"
            )));
        };
        let mut out = BTreeSet::new();
        for claim in claims {
            let node = ProvenanceNode::Claim(claim.clone());
            if !self.edges.contains(&(
                ProvenanceNode::Belief(belief.to_string()),
                ProvenanceEdge::RestsOn,
                node.clone(),
            )) {
                return Err(Error::invalid(format!(
                    "belief `{belief}` rests on claim `{claim}`, which is no longer in the \
                     graph; the chain is broken"
                )));
            }
            let documents = self.targets(&node, ProvenanceEdge::DerivedFrom);
            if documents.is_empty() {
                return Err(Error::invalid(format!(
                    "claim `{claim}` under belief `{belief}` has no source document"
                )));
            }
            for document in documents {
                let ProvenanceNode::Document(hash) = document else {
                    continue;
                };
                let sources = self.targets(document, ProvenanceEdge::PublishedBy);
                if sources.is_empty() {
                    return Err(Error::invalid(format!(
                        "document `{hash}` under belief `{belief}` names no source"
                    )));
                }
                for source in sources {
                    if let ProvenanceNode::Source(id) = source {
                        out.insert(BeliefEvidence {
                            claim: claim.clone(),
                            document_hash: hash.clone(),
                            source: id.clone(),
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    /// The sources a claim traces back to through its documents.
    pub fn sources_of(&self, claim: &str) -> BTreeSet<String> {
        let mut sources = BTreeSet::new();
        for document in self.targets(
            &ProvenanceNode::Claim(claim.to_string()),
            ProvenanceEdge::DerivedFrom,
        ) {
            for source in self.targets(document, ProvenanceEdge::PublishedBy) {
                if let ProvenanceNode::Source(id) = source {
                    sources.insert(id.clone());
                }
            }
        }
        sources
    }

    pub fn len(&self) -> usize {
        self.edges.len()
    }

    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    /// Every edge, in a stable order, for the record.
    pub fn edges(&self) -> impl Iterator<Item = &(ProvenanceNode, ProvenanceEdge, ProvenanceNode)> {
        self.edges.iter()
    }
}

/// What the fabric could and could not verify about a claim's authenticity
/// (R12-EVID-2034).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Authenticity {
    /// In `[0, 1]`: [`UNSIGNED_AUTHENTICITY`] plus what was verified.
    pub score: f64,
    /// Signals the fabric checked and credited.
    pub credited: Vec<String>,
    /// Signals carried and not credited, each with the reason.
    pub refused: Vec<String>,
    /// A signal contradicted the claim's own identity — a TLS domain that is
    /// not the source's host, a hash that is not the document's. Read by the
    /// poisoning detector as spoofing.
    pub spoofed: bool,
}

/// The host part of a source identity, if it is a URL.
fn host_of(identity: &str) -> Option<String> {
    let rest = identity
        .split_once("://")
        .map_or(identity, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next()?.split(':').next()?;
    (!host.is_empty() && host.contains('.')).then(|| host.to_ascii_lowercase())
}

/// Assess the signals a claim carries against what the fabric can verify.
///
/// `document_hash` is the SHA-256 the ingestion path took over the fetched
/// body; `registries` the identity registries this deployment trusts;
/// `pinned` the document hashes an independent channel vouched for;
/// `issuers` the committed issuer registry, read only to list a TLS domain
/// (a signature arrives already verified, as a token, ADR 0139).
///
/// **Nothing here credits a comparison of the claim with itself.** A hash
/// signal naming the fetched body, checked against the hash of that same
/// body, proves the copy is the copy; it says nothing about who wrote it,
/// and crediting it is how every production claim used to earn authenticity
/// it had not shown (R12-EVID-2034). Such a hash is credited only when it is
/// also in `pinned`; a hash that does *not* match the fetched document is
/// still spoofing, because then the body is not what its own declaration
/// says it is.
pub fn assess_authenticity(
    record: &EvidenceRecord,
    document_hash: Option<&str>,
    registries: &BTreeSet<String>,
    pinned: &BTreeSet<String>,
    issuers: &IssuerRegistry,
) -> Authenticity {
    let mut score = UNSIGNED_AUTHENTICITY;
    let mut credited = Vec::new();
    let mut refused = Vec::new();
    let mut spoofed = false;
    let mut identity_registered = false;
    for signal in &record.authenticity_signals {
        if let AuthenticitySignal::IdentityRegistered { registry } = signal
            && registries.contains(registry)
        {
            identity_registered = true;
        }
    }
    for signal in &record.authenticity_signals {
        match signal {
            AuthenticitySignal::HashVerified { algorithm, hash } => match document_hash {
                Some(document)
                    if algorithm.eq_ignore_ascii_case("sha256")
                        && hash == document
                        && pinned.contains(hash) =>
                {
                    score += INDEPENDENTLY_VOUCHED_CREDIT;
                    credited.push(format!(
                        "sha256 {} matches the fetched document and a hash pinned by an \
                             independent channel",
                        short(hash)
                    ));
                }
                Some(document) if algorithm.eq_ignore_ascii_case("sha256") && hash == document => {
                    refused.push(format!(
                        "sha256 {} matches the fetched document and nothing else: a hash \
                             checked against the body it was taken from shows the copy is \
                             intact, not who wrote it",
                        short(hash)
                    ));
                }
                Some(_) => {
                    spoofed = true;
                    refused.push(format!(
                        "{algorithm} {} does not match the fetched document",
                        short(hash)
                    ));
                }
                None => refused.push(format!(
                    "{algorithm} {} names no document this fabric holds",
                    short(hash)
                )),
            },
            AuthenticitySignal::TlsVerified { domain } => match host_of(&record.source_identity) {
                Some(host)
                    if host == domain.to_ascii_lowercase()
                        || host.ends_with(&format!(".{}", domain.to_ascii_lowercase())) =>
                {
                    score += TLS_HOST_CREDIT;
                    credited.push(format!("tls domain {domain} is the source's host"));
                    // ADR 0139 decision 4: full weight only when the committed
                    // registry also lists the domain. A lookalike domain the
                    // source happens to sit on keeps the host credit alone.
                    if let Some(issuer) = issuers.issuer_for_domain(domain) {
                        score += REGISTERED_IDENTITY_CREDIT;
                        credited.push(format!(
                            "tls domain {domain} is listed for issuer {} in the committed issuer \
                             registry",
                            issuer.issuer
                        ));
                    }
                }
                Some(host) => {
                    spoofed = true;
                    refused.push(format!(
                        "tls domain {domain} is not the source's host {host}"
                    ));
                }
                None => refused.push(format!(
                    "tls domain {domain} cannot be compared: the source identity names no host"
                )),
            },
            AuthenticitySignal::IdentityRegistered { registry } => {
                if registries.contains(registry) {
                    score += REGISTERED_IDENTITY_CREDIT;
                    credited.push(format!("identity registered with {registry}"));
                } else {
                    refused.push(format!(
                        "registry {registry} is not one this deployment trusts"
                    ));
                }
            }
            AuthenticitySignal::OfficialRelease { channel } => {
                if identity_registered {
                    score += 0.1;
                    credited.push(format!(
                        "official release on {channel} from a registered identity"
                    ));
                } else {
                    refused.push(format!(
                        "official-release channel {channel} claimed by an unregistered identity"
                    ));
                }
            }
            // ADR 0139 decision 3. The token is the verifier's; the fabric
            // never checks a signature, it reads whether one was checked. A
            // token decoded from bytes is the claim's own word that a check
            // happened, which is what the bare signer name used to be, and is
            // refused for the same reason. A verified token over bytes that
            // are not this record's document is spoofing: the signature is
            // real and is about something else.
            AuthenticitySignal::SignatureVerified { token } => {
                match (token.origin(), document_hash) {
                    (TokenOrigin::Decoded, _) => refused.push(format!(
                        "signature by {} under key {} asserted and not verified here: a token \
                     decoded from bytes is a claim that a check happened, not a check",
                        token.issuer(),
                        token.key_id()
                    )),
                    (_, Some(document)) if token.digest() == document => {
                        score += INDEPENDENTLY_VOUCHED_CREDIT;
                        credited.push(format!(
                        "signature by registered issuer {} under key {} verified over sha256 {}",
                        token.issuer(),
                        token.key_id(),
                        short(token.digest())
                    ));
                    }
                    (_, Some(_)) => {
                        spoofed = true;
                        refused.push(format!(
                            "signature by {} verified over sha256 {}, which is not the fetched \
                         document",
                            token.issuer(),
                            short(token.digest())
                        ));
                    }
                    (_, None) => refused.push(format!(
                        "signature by {} names sha256 {} and the fabric holds no document to \
                     compare it with",
                        token.issuer(),
                        short(token.digest())
                    )),
                }
            }
        }
    }
    Authenticity {
        score: score.min(1.0),
        credited,
        refused,
        spoofed,
    }
}

fn short(hash: &str) -> &str {
    &hash[..12.min(hash.len())]
}

/// A source's track record: how often its claims were later corroborated
/// or contradicted by the resolution of a contest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SourceHistory {
    pub claims: u64,
    pub corroborated: u64,
    pub contradicted: u64,
    pub impossible: u64,
    pub spoofed: u64,
    pub last_seen: Option<Timestamp>,
}

impl SourceHistory {
    /// Laplace-smoothed share of resolved claims that held up, in `(0, 1)`.
    /// A source with no resolved claims reads 0.5: unknown, not trusted.
    pub fn reliability(&self) -> f64 {
        (self.corroborated as f64 + 1.0) / ((self.corroborated + self.contradicted) as f64 + 2.0)
    }
}

/// What one claim asserts, as a key and a value. Two claims with the same
/// key and different values cannot both be true.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ClaimKey {
    pub subject: String,
    pub attribute: String,
    pub instant: Timestamp,
}

impl ClaimKey {
    /// The key of `record`, if its metadata names a subject, an attribute and
    /// a value — a claim that says nothing checkable has no key.
    pub fn of(record: &EvidenceRecord) -> Option<(Self, String)> {
        let subject = record.subject()?.to_string();
        let attribute = record.metadata.get(META_ATTRIBUTE)?.clone();
        let value = record.metadata.get(META_VALUE)?.clone();
        Some((
            Self {
                subject,
                attribute,
                instant: record.claim_instant(),
            },
            value,
        ))
    }
}

/// Competing values for one claim key, kept until resolved
/// (R12-EVID-2038). Nothing is deleted when two values disagree.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Contest {
    /// Each value and the claims asserting it.
    pub hypotheses: BTreeMap<String, BTreeSet<String>>,
    /// The value that won and the claim that resolved it.
    pub resolution: Option<Resolution>,
}

impl Contest {
    pub fn is_contested(&self) -> bool {
        self.hypotheses.len() > 1 && self.resolution.is_none()
    }
}

/// How a contest was resolved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Resolution {
    pub value: String,
    /// The later claim whose authenticity resolved it.
    pub resolved_by: String,
    pub at: Timestamp,
}

/// The fabric's outcome for one admitted claim.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EvidenceVerdict {
    pub id: String,
    pub temporal: TemporalConsistency,
    pub geographic: GeographicConsistency,
    pub authenticity: Authenticity,
    /// The source's reliability when the claim arrived.
    pub source_reliability: f64,
    /// confidence × authenticity × reliability, in `[0, 1]`. What a belief
    /// should be moved by; independent of how many copies of the claim exist.
    pub belief_weight: f64,
    pub corroborates: Vec<String>,
    pub contradicts: Vec<String>,
    /// A claim this verdict resolved a contest in favour of, if any.
    pub resolved: Option<ClaimKey>,
    /// False for a claim on a physically impossible timeline: ingested
    /// before it was published, or describing an event after its own
    /// publication. The ingestion stage quarantines it.
    pub admissible: bool,
}

/// The knowledge delta one batch of claims produced — what changed in what
/// the platform believes, as distinct from the claims themselves
/// (R12-DATA-2012's "knowledge delta").
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct KnowledgeDelta {
    /// Claim keys asserted for the first time.
    pub new_keys: Vec<ClaimKey>,
    /// Keys that became contested in this batch.
    pub contested: Vec<ClaimKey>,
    /// Keys resolved in this batch.
    pub resolved: Vec<ClaimKey>,
    /// Claims admitted and claims refused as inadmissible.
    pub admitted: u64,
    pub inadmissible: u64,
}

impl KnowledgeDelta {
    pub fn is_empty(&self) -> bool {
        self.new_keys.is_empty()
            && self.contested.is_empty()
            && self.resolved.is_empty()
            && self.admitted == 0
            && self.inadmissible == 0
    }

    /// This delta as a knowledge pack (R12-DATA-1036, 1041): the compact,
    /// schema-checked artifact derived knowledge is stored in, carrying
    /// which claim keys were asserted, contested and resolved between two
    /// fabric versions — never a claim's text or the document it came from.
    pub fn to_pack(
        &self,
        id: impl Into<String>,
        created: Timestamp,
        from_version: u64,
        to_version: u64,
    ) -> qip_contracts::knowledge_pack::KnowledgePack {
        let key = |prefix: &str, key: &ClaimKey| {
            format!(
                "{prefix}:{}/{}@{}",
                key.subject,
                key.attribute,
                key.instant.as_nanos()
            )
        };
        let mut added: Vec<String> = self.new_keys.iter().map(|k| key("asserted", k)).collect();
        added.extend(self.contested.iter().map(|k| key("contested", k)));
        added.extend(self.resolved.iter().map(|k| key("resolved", k)));
        let created_ms = u64::try_from(created.as_nanos() / 1_000_000).unwrap_or(0);
        qip_contracts::knowledge_pack::KnowledgePack::new(
            id,
            created_ms,
            qip_contracts::knowledge_pack::PackBody::WorldModelDelta {
                from_version,
                to_version,
                added,
                removed: Vec::new(),
            },
        )
    }

    /// Fold one verdict in.
    pub fn absorb(
        &mut self,
        verdict: &EvidenceVerdict,
        outcome: KeyOutcome,
        key: Option<ClaimKey>,
    ) {
        if verdict.admissible {
            self.admitted += 1;
        } else {
            self.inadmissible += 1;
        }
        if let Some(key) = key {
            match outcome {
                KeyOutcome::New => self.new_keys.push(key),
                KeyOutcome::BecameContested => self.contested.push(key),
                KeyOutcome::Unchanged => {}
            }
        }
        if let Some(resolved) = &verdict.resolved {
            self.resolved.push(resolved.clone());
        }
    }
}

/// What admitting a claim did to its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOutcome {
    New,
    BecameContested,
    Unchanged,
}

/// One admitted claim held by the fabric.
#[derive(Clone, Debug, Serialize)]
pub struct HeldEvidence {
    #[serde(skip)]
    pub record: EvidenceRecord,
    pub document_hash: Option<String>,
    pub verdict: EvidenceVerdict,
    /// A fingerprint of the claim's normalised statement, so the same text
    /// re-bylined by another source is recognised as one origin.
    pub statement_fingerprint: String,
}

/// [`EvidenceFabric::independent_origins`] over `held`, so `admit` can count
/// origins while it holds a contest mutably.
fn independent_origins_of<'a>(
    held: &VecDeque<HeldEvidence>,
    claims: impl IntoIterator<Item = &'a str>,
) -> usize {
    // Union-find over claims, joined when they share a document or a
    // statement fingerprint.
    let held: Vec<&HeldEvidence> = claims
        .into_iter()
        .filter_map(|id| held.iter().find(|h| h.record.id == id))
        .collect();

    let mut parent: Vec<usize> = (0..held.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for i in 0..held.len() {
        for j in (i + 1)..held.len() {
            let shared_document =
                held[i].document_hash.is_some() && held[i].document_hash == held[j].document_hash;
            let shared_text = held[i].statement_fingerprint == held[j].statement_fingerprint;
            if shared_document || shared_text {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                parent[a] = b;
            }
        }
    }
    (0..held.len())
        .map(|i| find(&mut parent, i))
        .collect::<BTreeSet<_>>()
        .len()
}

/// One claim the fabric admitted, as the event log keeps it (ADR 0152 §2):
/// the record exactly as it was handed to [`EvidenceFabric::admit`], the
/// document hash it was admitted with and the instant of admission. These
/// three are the whole input of `admit`, so a journal of them is enough to
/// derive every link, contest and resolution again; the links themselves are
/// never journaled, because a second copy of a derived fact is a second claim
/// that can disagree with the first.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JournaledClaim {
    pub record: EvidenceRecord,
    pub document_hash: Option<String>,
    pub admitted_at: Timestamp,
}

/// The bounded evidence store with its graph, contests and source records.
#[derive(Clone, Debug)]
pub struct EvidenceFabric {
    capacity: usize,
    source_capacity: usize,
    registries: BTreeSet<String>,
    /// Document hashes an independent channel vouched for — a vendor's
    /// published checksum, a hash a second fetch path agreed on. The only
    /// way a hash signal earns authenticity.
    pinned: BTreeSet<String>,
    /// The committed issuer registry (ADR 0139). Read only to list a TLS
    /// domain; the fabric verifies no signature against it.
    issuers: IssuerRegistry,
    held: VecDeque<HeldEvidence>,
    graph: ProvenanceGraph,
    contests: BTreeMap<ClaimKey, Contest>,
    sources: BTreeMap<String, SourceHistory>,
    /// Claims admitted since the fabric was made; the version a knowledge
    /// pack's delta runs between.
    version: u64,
}

impl Default for EvidenceFabric {
    fn default() -> Self {
        Self {
            capacity: DEFAULT_EVIDENCE_CAPACITY,
            source_capacity: DEFAULT_SOURCE_CAPACITY,
            registries: BTreeSet::new(),
            pinned: BTreeSet::new(),
            issuers: IssuerRegistry::empty(),
            held: VecDeque::new(),
            graph: ProvenanceGraph::default(),
            contests: BTreeMap::new(),
            sources: BTreeMap::new(),
            version: 0,
        }
    }
}

/// A statement as origin comparison reads it: lowercase, alphanumerics only,
/// whitespace collapsed — so punctuation and a changed byline do not make one
/// press release into two.
pub fn normalised_statement(statement: &str) -> String {
    statement
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Normalise a statement for origin comparison and hash it, so two records
/// that say the same thing in the same words share one fingerprint.
pub fn statement_fingerprint(statement: &str) -> String {
    qip_core::sha256_hex(normalised_statement(statement).as_bytes())
}

/// How many consecutive words make one shingle in [`statement_shingles`].
/// Three: a bigram matches on any two common words, a four-gram misses a
/// copy with one word changed every fourth word, which is the shape a
/// reworded campaign takes.
pub const SHINGLE_WORDS: usize = 3;

/// The word shingles of a statement (EVID-2039): every run of
/// [`SHINGLE_WORDS`] consecutive words of its normalised form, as a set. A
/// statement shorter than one shingle is its own single shingle, so two
/// short identical statements still compare as identical.
pub fn statement_shingles(statement: &str) -> BTreeSet<String> {
    let normalised = normalised_statement(statement);
    let words: Vec<&str> = normalised.split(' ').filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return BTreeSet::new();
    }
    if words.len() <= SHINGLE_WORDS {
        return BTreeSet::from([words.join(" ")]);
    }
    words.windows(SHINGLE_WORDS).map(|w| w.join(" ")).collect()
}

/// Jaccard similarity of two shingle sets: shared over combined, in
/// `[0, 1]`; zero when both are empty, because two statements that say
/// nothing are not copies of each other.
pub fn shingle_similarity(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let shared = a.intersection(b).count();
    let combined = a.len() + b.len() - shared;
    if combined == 0 {
        0.0
    } else {
        shared as f64 / combined as f64
    }
}

impl EvidenceFabric {
    /// A fabric holding at most `capacity` claims and `source_capacity`
    /// source histories. Refuses a zero capacity, which would hold nothing
    /// and check every claim against nothing.
    pub fn with_capacity(capacity: usize, source_capacity: usize) -> Result<Self> {
        if capacity == 0 || source_capacity == 0 {
            return Err(Error::invalid(
                "an evidence fabric with zero capacity checks every claim against nothing; give \
                 it room for at least one claim and one source",
            ));
        }
        Ok(Self {
            capacity,
            source_capacity,
            ..Self::default()
        })
    }

    /// Derive the fabric a journal describes: re-admit `claims` in journal
    /// order, each at its recorded instant, into this fabric.
    ///
    /// `self` must be an empty fabric configured as the one that wrote the
    /// journal (capacity, trusted registries, pinned hashes): admission is a
    /// function of those and of the order, and a rebuild that differed in
    /// either would be a different belief presented as a recovered one. A
    /// fabric that already holds a claim is refused, and so is a journaled
    /// claim the fabric refuses: the journal holds only claims that were
    /// admitted, so a refusal means the journal or the configuration is not
    /// the one that wrote it, and skipping the claim would rebuild a fabric
    /// that quietly disagrees with the one before the restart.
    pub fn rebuild(mut self, claims: impl IntoIterator<Item = JournaledClaim>) -> Result<Self> {
        if !self.is_empty() || self.version != 0 {
            return Err(Error::invalid(
                "a fabric is rebuilt from the journal into an empty fabric; this one already \
                 holds claims, and replaying onto them would corroborate the journal with itself",
            ));
        }
        for mut claim in claims {
            let id = claim.record.id.clone();
            // The journal is the platform's own hash-chained log, and every
            // token in it was a verified one when its claim was admitted:
            // only `verify_detached` makes a token `admit` credits. Decoding
            // forgets that, so replay restores it here — the one door that
            // does — or the rebuilt fabric would weigh the same claim lower
            // than the fabric that journaled it (ADR 0508 decision 2).
            for signal in &mut claim.record.authenticity_signals {
                if let AuthenticitySignal::SignatureVerified { token } = signal {
                    *token = token.clone().journaled();
                }
            }
            self.admit(
                claim.record,
                claim.document_hash.as_deref(),
                claim.admitted_at,
            )
            .map_err(|error| {
                Error::invalid(format!(
                    "journaled claim `{id}` is refused on replay ({}); the journal was not \
                         written by a fabric configured like this one",
                    error.message()
                ))
            })?;
        }
        Ok(self)
    }

    /// Hold the committed issuer registry, so a TLS domain it lists is
    /// credited as a registered identity (ADR 0139 decision 4). A fabric
    /// rebuilt from a journal must be given the same registry as the one
    /// that wrote it, like its trusted registries and pins.
    pub fn trusting_issuers(mut self, issuers: IssuerRegistry) -> Self {
        self.issuers = issuers;
        self
    }

    /// Trust `registry` as an identity registry for authenticity.
    pub fn trusting_registry(mut self, registry: impl Into<String>) -> Self {
        self.registries.insert(registry.into());
        self
    }

    /// Pin `hash` as a document hash an independent channel vouched for,
    /// so a claim derived from that document and naming it is credited.
    /// Bounded like everything else here: past the claim capacity the
    /// smallest pin is dropped, which loses a credit and never grants one.
    pub fn pin_document_hash(&mut self, hash: impl Into<String>) {
        self.pinned.insert(hash.into());
        while self.pinned.len() > self.capacity {
            self.pinned.pop_first();
        }
    }

    /// [`Self::pin_document_hash`], by value.
    pub fn pinning_document_hash(mut self, hash: impl Into<String>) -> Self {
        self.pin_document_hash(hash);
        self
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Claims admitted so far, evicted ones included.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn held(&self) -> impl Iterator<Item = &HeldEvidence> {
        self.held.iter()
    }

    pub fn get(&self, id: &str) -> Option<&HeldEvidence> {
        self.held.iter().find(|held| held.record.id == id)
    }

    /// Bind a belief to the claims it rests on; see
    /// [`ProvenanceGraph::bind_belief`].
    pub fn bind_belief(&mut self, belief: &str, claims: &BTreeSet<String>) -> Result<()> {
        self.graph.bind_belief(belief, claims)
    }

    pub fn graph(&self) -> &ProvenanceGraph {
        &self.graph
    }

    pub fn contests(&self) -> &BTreeMap<ClaimKey, Contest> {
        &self.contests
    }

    pub fn source_history(&self, source: &str) -> Option<&SourceHistory> {
        self.sources.get(source)
    }

    pub fn sources(&self) -> &BTreeMap<String, SourceHistory> {
        &self.sources
    }

    /// How many independent origins stand behind `claims`: claims derived
    /// from one document, or carrying one normalised statement, count once
    /// however many sources repeat them (R12-EVID-2035). Ten copies of one
    /// press release are one origin.
    pub fn independent_origins<'a>(&self, claims: impl IntoIterator<Item = &'a str>) -> usize {
        independent_origins_of(&self.held, claims)
    }

    /// Check, link, weigh and hold one claim. See the module doc for the
    /// order. Refuses a claim with incomplete provenance or a duplicate id;
    /// returns an inadmissible verdict (still held, so the poisoning
    /// detector can see the pattern) for an impossible timeline.
    pub fn admit(
        &mut self,
        record: EvidenceRecord,
        document_hash: Option<&str>,
        now: Timestamp,
    ) -> Result<(EvidenceVerdict, KeyOutcome)> {
        if !record.is_complete() || record.id.trim().is_empty() {
            return Err(Error::invalid(format!(
                "evidence `{}` from `{}` has incomplete provenance and is refused before it can \
                 be weighed",
                record.id, record.source_identity
            )));
        }
        // The statement is public and mutable after construction, so the
        // bound is held here too: this is the only door into the fabric and,
        // through it, into the journal (R12-DATA-1041).
        crate::evidence::check_statement_length(&record.id, &record.statement)?;
        if self.get(&record.id).is_some() {
            return Err(Error::invalid(format!(
                "evidence `{}` is already held; a claim admitted twice would corroborate itself",
                record.id
            )));
        }
        let temporal = record.check_temporal_consistency(self.held.iter().map(|h| &h.record));
        let geographic = record.check_geographic_consistency(self.held.iter().map(|h| &h.record));
        let mut authenticity = assess_authenticity(
            &record,
            document_hash,
            &self.registries,
            &self.pinned,
            &self.issuers,
        );
        let admissible = !matches!(
            temporal,
            TemporalConsistency::ViolatesPhysicalTimeline { .. }
                | TemporalConsistency::PostdatesSource { .. }
        );
        let fingerprint = statement_fingerprint(&record.statement);

        // Linking, through the contest for this claim's key.
        let mut corroborates = Vec::new();
        let mut contradicts = Vec::new();
        let mut outcome = KeyOutcome::Unchanged;
        let mut resolved = None;
        let keyed = ClaimKey::of(&record);
        if admissible && let Some((key, value)) = &keyed {
            let contest = self.contests.entry(key.clone()).or_default();
            let was_contested = contest.hypotheses.len() > 1;
            if contest.hypotheses.is_empty() {
                outcome = KeyOutcome::New;
            }
            for (held_value, ids) in &contest.hypotheses {
                for id in ids {
                    let Some(other) = self.held.iter().find(|h| &h.record.id == id) else {
                        continue;
                    };
                    let same_origin = other.statement_fingerprint == fingerprint
                        || (document_hash.is_some()
                            && other.document_hash.as_deref() == document_hash);
                    if held_value == value {
                        if !same_origin {
                            corroborates.push(id.clone());
                        }
                    } else {
                        contradicts.push(id.clone());
                    }
                }
            }
            contest
                .hypotheses
                .entry(value.clone())
                .or_default()
                .insert(record.id.clone());
            if !was_contested && contest.hypotheses.len() > 1 {
                outcome = KeyOutcome::BecameContested;
            }
            // Corroboration from other sources, counted by independent
            // origin, is the authenticity production evidence can actually
            // earn: see [`CORROBORATION_CREDIT`]. Taken before the resolution
            // check below, so a genuinely corroborated value can settle a
            // contest and a self-confirming one cannot.
            let others: Vec<&str> = corroborates
                .iter()
                .filter(|id| {
                    self.held.iter().any(|held| {
                        &held.record.id == *id
                            && held.record.source_identity != record.source_identity
                    })
                })
                .map(String::as_str)
                .collect();
            let origins = independent_origins_of(&self.held, others.iter().copied())
                .min(MAX_CORROBORATING_ORIGINS);
            if origins > 0 {
                authenticity.score =
                    (authenticity.score + CORROBORATION_CREDIT * origins as f64).min(1.0);
                authenticity.credited.push(format!(
                    "corroborated by {origins} independent origin(s) at other sources"
                ));
            }
            // A later, authentic claim resolves a live contest in favour of
            // its value; the losing hypotheses stay on the record.
            if contest.hypotheses.len() > 1
                && contest.resolution.is_none()
                && authenticity.score >= RESOLVING_AUTHENTICITY
            {
                contest.resolution = Some(Resolution {
                    value: value.clone(),
                    resolved_by: record.id.clone(),
                    at: now,
                });
                resolved = Some(key.clone());
            }
        }

        let history = self
            .sources
            .entry(record.source_identity.clone())
            .or_default();
        history.claims += 1;
        history.last_seen = Some(now);
        if !admissible {
            history.impossible += 1;
        }
        if authenticity.spoofed {
            history.spoofed += 1;
        }
        let source_reliability = history.reliability();
        let belief_weight = if admissible {
            (record.confidence * authenticity.score * source_reliability).clamp(0.0, 1.0)
        } else {
            0.0
        };

        if let (Some(key), Some(_)) = (&resolved, &keyed) {
            self.score_resolution(key);
        }

        // The graph.
        let claim = ProvenanceNode::Claim(record.id.clone());
        let document = ProvenanceNode::Document(
            document_hash.map_or_else(|| format!("unhashed:{}", record.id), str::to_string),
        );
        let source = ProvenanceNode::Source(record.source_identity.clone());
        self.graph
            .link(claim.clone(), ProvenanceEdge::DerivedFrom, document.clone());
        self.graph
            .link(document, ProvenanceEdge::PublishedBy, source);
        for id in &corroborates {
            self.graph.link(
                claim.clone(),
                ProvenanceEdge::Corroborates,
                ProvenanceNode::Claim(id.clone()),
            );
        }
        for id in &contradicts {
            self.graph.link(
                claim.clone(),
                ProvenanceEdge::Contradicts,
                ProvenanceNode::Claim(id.clone()),
            );
        }
        // Both relations are symmetric, and are recorded on both claims: the
        // earlier claim learned nothing of a later one that agreed or
        // disagreed with it, so reading the earlier record — the one a
        // contest was opened on — showed it uncontested (R12-EVID-2032).
        for id in &corroborates {
            self.graph.link(
                ProvenanceNode::Claim(id.clone()),
                ProvenanceEdge::Corroborates,
                claim.clone(),
            );
        }
        for id in &contradicts {
            self.graph.link(
                ProvenanceNode::Claim(id.clone()),
                ProvenanceEdge::Contradicts,
                claim.clone(),
            );
        }
        for held in self.held.iter_mut() {
            if corroborates.contains(&held.record.id) {
                held.record.corroborates.push(record.id.clone());
            }
            if contradicts.contains(&held.record.id) {
                held.record.contradicts.push(record.id.clone());
            }
        }

        let mut record = record;
        record.temporal_consistency = Some(temporal.clone());
        record.geographic_consistency = Some(geographic.clone());
        for id in &corroborates {
            record.corroborates.push(id.clone());
        }
        for id in &contradicts {
            record.contradicts.push(id.clone());
        }
        let verdict = EvidenceVerdict {
            id: record.id.clone(),
            temporal,
            geographic,
            authenticity,
            source_reliability,
            belief_weight,
            corroborates,
            contradicts,
            resolved,
            admissible,
        };
        self.held.push_back(HeldEvidence {
            record,
            document_hash: document_hash.map(str::to_string),
            verdict: verdict.clone(),
            statement_fingerprint: fingerprint,
        });
        self.version = self.version.saturating_add(1);
        self.evict();
        Ok((verdict, outcome))
    }

    /// Credit the sources behind the winning value and debit those behind
    /// the losing ones — the only place a track record moves, because only
    /// a resolution says who was right.
    fn score_resolution(&mut self, key: &ClaimKey) {
        let Some(contest) = self.contests.get(key) else {
            return;
        };
        let Some(resolution) = &contest.resolution else {
            return;
        };
        let mut credit: Vec<(String, bool)> = Vec::new();
        for (value, ids) in &contest.hypotheses {
            for id in ids {
                if *id == resolution.resolved_by {
                    continue;
                }
                if let Some(held) = self.held.iter().find(|h| &h.record.id == id) {
                    credit.push((
                        held.record.source_identity.clone(),
                        *value == resolution.value,
                    ));
                }
            }
        }
        for (source, won) in credit {
            let history = self.sources.entry(source).or_default();
            if won {
                history.corroborated += 1;
            } else {
                history.contradicted += 1;
            }
        }
    }

    fn evict(&mut self) {
        while self.held.len() > self.capacity {
            // The oldest claim that stands in no open contest goes first: an
            // eviction that took a contested claim dropped a competing
            // hypothesis, and the later evidence that would have resolved the
            // contest then found one side and resolved nothing (R12-EVID-2038).
            // Only when every held claim is contested does the oldest go
            // anyway, so the bound still holds.
            let contested: BTreeSet<&str> = self
                .contests
                .values()
                .filter(|contest| contest.is_contested())
                .flat_map(|contest| contest.hypotheses.values().flatten())
                .map(String::as_str)
                .collect();
            let index = self
                .held
                .iter()
                .position(|held| !contested.contains(held.record.id.as_str()))
                .unwrap_or(0);
            let Some(oldest) = self.held.remove(index) else {
                break;
            };
            let id = oldest.record.id;
            self.graph.forget_claim(&id);
            // The relation was recorded on both claims; the survivor must not
            // name a claim the fabric no longer holds.
            for held in self.held.iter_mut() {
                held.record.corroborates.retain(|other| *other != id);
                held.record.contradicts.retain(|other| *other != id);
            }
            self.contests.retain(|_, contest| {
                for ids in contest.hypotheses.values_mut() {
                    ids.remove(&id);
                }
                contest.hypotheses.retain(|_, ids| !ids.is_empty());
                !contest.hypotheses.is_empty()
            });
        }
        while self.sources.len() > self.source_capacity {
            // Drop the source seen least recently; ties broken by name so
            // the choice replays.
            let Some(stalest) = self
                .sources
                .iter()
                .min_by(|a, b| a.1.last_seen.cmp(&b.1.last_seen).then(a.0.cmp(b.0)))
                .map(|(name, _)| name.clone())
            else {
                break;
            };
            self.sources.remove(&stalest);
        }
    }
}
