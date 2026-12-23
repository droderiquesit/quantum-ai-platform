//! Retrieval-grounded reasoning: citations, contradictions, uncertainty and
//! numeric provenance.
//!
//! A proposal over world knowledge must cite the evidence ids it rests on, and
//! a claim with no supporting evidence has no decision authority. Contradictions
//! in the evidence graph are surfaced in the report rather than hidden. A
//! language-model answer carrying a number is rejected by the workspace
//! [`qip_ai::NumericGuard`]: numbers are observed or computed, never generated.

use qip_ai::NumericGuard;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Whether a piece of evidence supports or opposes its topic's claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Polarity {
    Supports,
    Opposes,
}

/// One evidence record, with provenance back to its source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub id: String,
    pub topic: String,
    pub claim: String,
    pub polarity: Polarity,
    pub source: String,
}

/// The evidence graph: records keyed by evidence id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceGraph {
    records: BTreeMap<String, EvidenceRecord>,
}

impl EvidenceGraph {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a record. A duplicate id or a record missing provenance is refused.
    pub fn insert(&mut self, record: EvidenceRecord) -> Result<()> {
        if record.id.trim().is_empty()
            || record.topic.trim().is_empty()
            || record.claim.trim().is_empty()
            || record.source.trim().is_empty()
        {
            return Err(Error::invalid(
                "an evidence record must carry an id, topic, claim and source",
            ));
        }
        if self.records.contains_key(&record.id) {
            return Err(Error::invalid(format!(
                "evidence id {} is already in the graph; duplicates are refused",
                record.id
            )));
        }
        self.records.insert(record.id.clone(), record);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&EvidenceRecord> {
        self.records.get(id)
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Every topic on which the graph holds both supporting and opposing
    /// evidence. A contradiction is never resolved by hiding one side.
    pub fn contradictions(&self, topic: &str) -> Vec<Contradiction> {
        let mut supporting = Vec::new();
        let mut opposing = Vec::new();
        for record in self.records.values() {
            if record.topic != topic {
                continue;
            }
            match record.polarity {
                Polarity::Supports => supporting.push(record.id.clone()),
                Polarity::Opposes => opposing.push(record.id.clone()),
            }
        }
        if supporting.is_empty() || opposing.is_empty() {
            Vec::new()
        } else {
            vec![Contradiction {
                topic: topic.to_string(),
                supporting,
                opposing,
            }]
        }
    }
}

/// Both sides of a contradiction on one topic, kept visible.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contradiction {
    pub topic: String,
    pub supporting: Vec<String>,
    pub opposing: Vec<String>,
}

/// A model proposal offered for decision use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundedProposal {
    pub id: String,
    pub topic: String,
    pub summary: String,
    pub evidence_ids: Vec<String>,
    pub uncertainty: String,
}

/// The result of validating a proposal: what it cited, what contradicts it,
/// and whether it therefore carries any decision authority.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundingReport {
    pub proposal_id: String,
    pub cited: Vec<EvidenceRecord>,
    pub contradictions: Vec<Contradiction>,
    pub uncertainty: String,
    pub decision_authority: bool,
}

/// Validate a proposal against the evidence graph.
///
/// A proposal with no evidence ids is refused outright. Every cited id must
/// exist. A contradiction on the proposal's topic is returned in the report
/// and removes decision authority: a claim can be discussed while contested,
/// but it cannot decide.
pub fn validate_proposal(
    proposal: &GroundedProposal,
    graph: &EvidenceGraph,
) -> Result<GroundingReport> {
    if proposal.id.trim().is_empty()
        || proposal.topic.trim().is_empty()
        || proposal.summary.trim().is_empty()
        || proposal.uncertainty.trim().is_empty()
    {
        return Err(Error::invalid(
            "a proposal must carry an id, topic, summary and uncertainty statement",
        ));
    }
    if proposal.evidence_ids.is_empty() {
        return Err(Error::denied(format!(
            "proposal {} cites no evidence ids; a claim with no supporting evidence has no \
             decision authority",
            proposal.id
        )));
    }
    let mut cited = Vec::new();
    for id in &proposal.evidence_ids {
        let record = graph.get(id).ok_or_else(|| {
            Error::not_found(format!(
                "proposal {} cites evidence id {id}, which is not in the evidence graph",
                proposal.id
            ))
        })?;
        cited.push(record.clone());
    }
    let contradictions = graph.contradictions(&proposal.topic);
    let decision_authority = contradictions.is_empty();
    Ok(GroundingReport {
        proposal_id: proposal.id.clone(),
        cited,
        contradictions,
        uncertainty: proposal.uncertainty.clone(),
        decision_authority,
    })
}

/// Reject any language-model answer carrying a numeric value. The workspace's
/// `NumericGuard` is the one guard; a model-supplied number is refused before
/// a caller can read it.
pub fn validate_model_answer(answer: &Value) -> Result<()> {
    NumericGuard::enforce(answer)
}
