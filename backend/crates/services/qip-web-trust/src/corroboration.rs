//! Canonical-source precedence and corroboration for scraped claims (§35.5).
//!
//! Scraped text is never truth. Each claim enters with provenance, is grouped
//! with duplicates of the same assertion, and is weighted by source
//! independence and canonical precedence: an official record outranks an
//! aggregator, and an aggregator outranks commentary. Ten copies of one press
//! release share one origin and one independence group, so they count as one
//! source and cannot raise confidence. A disagreement is preserved as a
//! contradiction record; the losing claim is never deleted.
//!
//! The failure this prevents: a crawler's own score or a pile of syndicated
//! copies presenting itself as independent agreement, and a contradiction
//! disappearing because the louder side outranked it.

use qip_core::{Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical precedence of a source. The ordering is the precedence order:
/// commentary < aggregator < official record (regulator, exchange filing,
/// court record or official statistics release).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SourceTier {
    /// Commentary, blogs, social posts and summaries.
    Commentary,
    /// Aggregators, newswires and secondary summaries.
    Aggregator,
    /// Regulators, exchange filings, court records and official statistics.
    Official,
}

impl SourceTier {
    /// Confidence, in basis points of a whole, carried by one independent
    /// origin at this tier.
    pub fn base_confidence_bps(self) -> u32 {
        match self {
            Self::Commentary => 1_000,
            Self::Aggregator => 3_000,
            Self::Official => 6_000,
        }
    }

    /// Short label used in evidence and test messages.
    pub fn label(self) -> &'static str {
        match self {
            Self::Commentary => "commentary",
            Self::Aggregator => "aggregator",
            Self::Official => "official",
        }
    }
}

/// Confidence added, in basis points, for each further independent origin that
/// supports the same assertion.
pub const EXTRA_INDEPENDENT_SOURCE_BPS: u32 = 1_500;

/// Ceiling of a resolution's confidence, in basis points.
pub const MAX_CONFIDENCE_BPS: u32 = 10_000;

/// A scraped claim with its provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// Unique identifier of this claim record.
    pub id: String,
    /// Identifier of the source that made the claim.
    pub source_id: String,
    /// Canonical tier of the source.
    pub tier: SourceTier,
    /// Sources sharing this group depend on a common origin and are not
    /// independent of one another.
    pub independence_group: String,
    /// Originating document. Copies of one press release share this value.
    pub origin: String,
    /// Entity or subject the claim is about.
    pub subject: String,
    /// Attribute of the subject the claim asserts.
    pub attribute: String,
    /// Asserted value.
    pub value: String,
    /// The statement as extracted, never treated as a fact.
    pub statement: String,
    /// When the source published the claim.
    pub observed_at: Timestamp,
}

impl Claim {
    /// Check the provenance fields the claim cannot enter without.
    pub fn validate(&self) -> Result<()> {
        for (field, value) in [
            ("id", self.id.as_str()),
            ("source_id", self.source_id.as_str()),
            ("independence_group", self.independence_group.as_str()),
            ("origin", self.origin.as_str()),
            ("subject", self.subject.as_str()),
            ("attribute", self.attribute.as_str()),
            ("value", self.value.as_str()),
            ("statement", self.statement.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "scraped claim `{}` has an empty {field}; a claim without provenance cannot \
                     enter evidence",
                    self.id
                )));
            }
        }
        Ok(())
    }
}

/// A claim that disagrees with the canonical resolution of the same subject
/// and attribute. It stays stored and is surfaced, never deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contradiction {
    /// Identifier of the disagreeing claim.
    pub claim_id: String,
    /// Source that made the disagreeing claim.
    pub source_id: String,
    /// Canonical tier of that source.
    pub tier: SourceTier,
    /// Value the disagreeing claim asserts.
    pub value: String,
}

/// What the book has resolved for one subject and attribute, computed from
/// the stored claims only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    /// Subject of the resolution.
    pub subject: String,
    /// Attribute of the resolution.
    pub attribute: String,
    /// The canonical value after precedence and corroboration.
    pub value: String,
    /// The claim that carries the canonical value and the highest tier.
    pub canonical_claim_id: String,
    /// Tier of the canonical claim's source.
    pub tier: SourceTier,
    /// Confidence in basis points, computed from independent origins.
    pub confidence_bps: u32,
    /// Number of independent origins supporting the canonical value.
    pub independent_sources: usize,
    /// Copies of the canonical value folded into the same consolidated claim.
    pub duplicate_copies: usize,
    /// All claim records that support the canonical value.
    pub supporting_claim_ids: Vec<String>,
    /// Claims asserting a different value for the same subject and attribute.
    pub contradictions: Vec<Contradiction>,
}

/// Result of admitting one claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Admission {
    /// Identifier of the admitted claim.
    pub claim_id: String,
    /// True when the claim collapsed into an existing claim of the same value
    /// from the same origin or independence group.
    pub collapsed: bool,
    /// Consolidated claim identifier of the value group the claim joined.
    pub consolidated_claim_id: String,
    /// Confidence in basis points of the resolution after admission.
    pub confidence_bps: u32,
    /// Independent origins supporting the value group after admission.
    pub independent_sources: usize,
    /// Identifiers of stored claims that disagree with this claim's value.
    pub contradicts: Vec<String>,
}

/// The evidence book of scraped claims. Claims are stored once and the
/// resolution is computed from them; a duplicate copy collapses into the
/// existing value group rather than adding a second independent vote.
#[derive(Debug, Clone, Default)]
pub struct CorroborationBook {
    claims: BTreeMap<String, Claim>,
}

impl CorroborationBook {
    /// An empty book.
    pub fn new() -> Self {
        Self::default()
    }

    /// Admit one claim with its provenance.
    ///
    /// Refuses an incomplete claim and a duplicate identifier. Returns the
    /// consolidation verdict and the identifiers of stored claims that
    /// contradict it.
    pub fn admit(&mut self, claim: Claim) -> Result<Admission> {
        claim.validate()?;
        if self.claims.contains_key(&claim.id) {
            return Err(Error::invalid(format!(
                "claim id `{}` is already in the evidence book",
                claim.id
            )));
        }
        let key = (
            normalize_key(&claim.subject),
            normalize_key(&claim.attribute),
        );
        let normalized_value = normalize_value(&claim.value);

        let mut collapsed = false;
        let mut consolidated_claim_id = claim.id.clone();
        let mut contradicts = Vec::new();
        for existing in self.claims.values() {
            if existing.subject != claim.subject && normalize_key(&existing.subject) != key.0 {
                continue;
            }
            if normalize_key(&existing.attribute) != key.1 {
                continue;
            }
            if normalize_value(&existing.value) == normalized_value {
                let same_release = existing.origin == claim.origin
                    || existing.independence_group == claim.independence_group;
                if same_release {
                    collapsed = true;
                    if earliest(&existing.id, &consolidated_claim_id) == existing.id {
                        consolidated_claim_id = existing.id.clone();
                    }
                }
            } else {
                contradicts.push(existing.id.clone());
            }
        }
        contradicts.sort();
        contradicts.dedup();

        let subject = claim.subject.clone();
        let attribute = claim.attribute.clone();
        let id = claim.id.clone();
        self.claims.insert(id.clone(), claim);

        let resolution = self
            .resolution(&subject, &attribute)
            .ok_or_else(|| Error::invalid("admitted claim produced no resolution"))?;
        Ok(Admission {
            claim_id: id,
            collapsed,
            consolidated_claim_id,
            confidence_bps: resolution.confidence_bps,
            independent_sources: resolution.independent_sources,
            contradicts,
        })
    }

    /// Number of claim records stored.
    pub fn claim_count(&self) -> usize {
        self.claims.len()
    }

    /// Resolve one subject and attribute from the claims stored.
    ///
    /// Returns `None` when no claim names that subject and attribute.
    pub fn resolution(&self, subject: &str, attribute: &str) -> Option<Resolution> {
        let subject_key = normalize_key(subject);
        let attribute_key = normalize_key(attribute);
        let matching: Vec<&Claim> = self
            .claims
            .values()
            .filter(|claim| {
                normalize_key(&claim.subject) == subject_key
                    && normalize_key(&claim.attribute) == attribute_key
            })
            .collect();
        if matching.is_empty() {
            return None;
        }

        let mut groups: BTreeMap<String, Vec<&Claim>> = BTreeMap::new();
        for claim in &matching {
            groups
                .entry(normalize_value(&claim.value))
                .or_default()
                .push(*claim);
        }

        let mut scored: Vec<ValueGroup> = groups
            .into_iter()
            .map(|(normalized, claims)| score_group(&normalized, claims))
            .collect();
        // Highest tier first, then the best corroborated confidence, then the
        // lexicographically smallest value for a deterministic tie-break.
        scored.sort_by(|a, b| {
            b.tier
                .cmp(&a.tier)
                .then(b.confidence_bps.cmp(&a.confidence_bps))
                .then(a.normalized_value.cmp(&b.normalized_value))
        });
        let canonical = scored.first()?.clone();
        let contradictions = scored
            .iter()
            .skip(1)
            .flat_map(|group| group.claims.iter())
            .map(|claim| Contradiction {
                claim_id: claim.id.clone(),
                source_id: claim.source_id.clone(),
                tier: claim.tier,
                value: claim.value.clone(),
            })
            .collect();

        Some(Resolution {
            subject: canonical.subject,
            attribute: canonical.attribute,
            value: canonical.value,
            canonical_claim_id: canonical.canonical_claim_id,
            tier: canonical.tier,
            confidence_bps: canonical.confidence_bps,
            independent_sources: canonical.independent_sources,
            duplicate_copies: canonical.duplicate_copies,
            supporting_claim_ids: canonical.supporting_claim_ids,
            contradictions,
        })
    }
}

#[derive(Debug, Clone)]
struct ValueGroup {
    normalized_value: String,
    value: String,
    subject: String,
    attribute: String,
    tier: SourceTier,
    canonical_claim_id: String,
    confidence_bps: u32,
    independent_sources: usize,
    duplicate_copies: usize,
    supporting_claim_ids: Vec<String>,
    claims: Vec<Claim>,
}

fn score_group(normalized_value: &str, mut claims: Vec<&Claim>) -> ValueGroup {
    // BTreeMap iteration already orders by claim id; sort explicitly so the
    // canonical pick does not depend on the caller's insertion order.
    claims.sort_by(|a, b| a.id.cmp(&b.id));
    let independent: BTreeSet<&str> = claims
        .iter()
        .map(|claim| claim.independence_group.as_str())
        .collect();
    let independent_sources = independent.len().max(1);
    let extra =
        (independent_sources.saturating_sub(1) as u32).saturating_mul(EXTRA_INDEPENDENT_SOURCE_BPS);
    let best_tier = claims
        .iter()
        .map(|claim| claim.tier)
        .max()
        .unwrap_or(SourceTier::Commentary);
    let confidence_bps = best_tier
        .base_confidence_bps()
        .saturating_add(extra)
        .min(MAX_CONFIDENCE_BPS);
    let canonical = claims
        .iter()
        .filter(|claim| claim.tier == best_tier)
        .min_by(|a, b| a.observed_at.cmp(&b.observed_at).then(a.id.cmp(&b.id)))
        .copied()
        .or_else(|| claims.first().copied());
    let canonical = match canonical {
        Some(claim) => claim,
        None => {
            // Premise: a value group is built from at least one claim.
            return ValueGroup {
                normalized_value: normalized_value.to_string(),
                value: normalized_value.to_string(),
                subject: String::new(),
                attribute: String::new(),
                tier: SourceTier::Commentary,
                canonical_claim_id: String::new(),
                confidence_bps: 0,
                independent_sources: 0,
                duplicate_copies: 0,
                supporting_claim_ids: Vec::new(),
                claims: Vec::new(),
            };
        }
    };
    let duplicate_copies = claims.len().saturating_sub(independent_sources);
    ValueGroup {
        normalized_value: normalized_value.to_string(),
        value: canonical.value.clone(),
        subject: canonical.subject.clone(),
        attribute: canonical.attribute.clone(),
        tier: canonical.tier,
        canonical_claim_id: canonical.id.clone(),
        confidence_bps,
        independent_sources,
        duplicate_copies,
        supporting_claim_ids: claims.iter().map(|claim| claim.id.clone()).collect(),
        claims: claims.into_iter().cloned().collect(),
    }
}

fn normalize_key(value: &str) -> String {
    normalize_value(value)
}

fn normalize_value(value: &str) -> String {
    value
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn earliest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a <= b { a } else { b }
}
