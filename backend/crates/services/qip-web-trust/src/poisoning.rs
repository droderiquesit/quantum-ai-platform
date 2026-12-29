//! Poisoning and synthetic-content defence (§35.6).
//!
//! A source whose behaviour shows spam, coordinated inauthentic posting,
//! synthetic content, a poisoned feed or an anomaly is quarantined with a
//! recorded reason, its reputation decays, and its claims stop entering the
//! world-model intake. Fetched content is data only: it cannot invoke a tool,
//! change a policy or spend a budget.
//!
//! The failure this prevents: a poisoned feed reaching the world model and
//! corrupting every forecast downstream of it, and an injected instruction in
//! a scraped page being mistaken for an instruction to an agent.

use qip_core::untrusted::Untrusted;
use qip_core::{Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Starting reputation of a newly registered source, in basis points.
pub const INITIAL_REPUTATION_BPS: u32 = 5_000;

/// Highest reputation a source may reach, in basis points.
pub const MAX_REPUTATION_BPS: u32 = 10_000;

/// Reputation gained for one verified contribution.
pub const VERIFIED_CONTRIBUTION_GAIN_BPS: u32 = 100;

/// Reputation lost for one detected poisoning observation.
pub const POISONING_DECAY_BPS: u32 = 2_000;

/// Reputation lost for one contradiction, staleness event or other recorded
/// cause.
pub const RECORDED_DECAY_BPS: u32 = 500;

/// Detection thresholds over one observed behaviour snapshot.
pub const SPAM_HITS_THRESHOLD: u32 = 3;
/// Share of duplicate posts, in basis points, at which coordination is
/// suspected.
pub const COORDINATED_DUPLICATE_RATIO_BPS: u32 = 4_000;
/// Number of synthetic-content markers at which content is suspected.
pub const SYNTHETIC_HITS_THRESHOLD: u32 = 2;
/// Number of poisoned-feed or injection markers at which a feed is suspected.
pub const POISON_HITS_THRESHOLD: u32 = 2;
/// Anomaly score, in basis points, at which source behaviour is anomalous.
pub const ANOMALY_SCORE_BPS: u32 = 8_000;

/// A suspected poisoning signal (§35.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PoisonSignal {
    /// Spam content.
    Spam,
    /// Coordinated inauthentic behaviour.
    CoordinatedInauthenticBehaviour,
    /// Synthetic or machine-generated content.
    SyntheticContent,
    /// Poisoned feed markers or injected instructions.
    PoisonedFeed,
    /// Anomalous source behaviour.
    AnomalousSourceBehaviour,
}

impl PoisonSignal {
    /// Short label stored in the quarantine reason.
    pub fn label(self) -> &'static str {
        match self {
            Self::Spam => "spam",
            Self::CoordinatedInauthenticBehaviour => "coordinated_inauthentic_behaviour",
            Self::SyntheticContent => "synthetic_content",
            Self::PoisonedFeed => "poisoned_feed",
            Self::AnomalousSourceBehaviour => "anomalous_source_behaviour",
        }
    }
}

/// Observed behaviour of one source over the current window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceBehaviour {
    /// Source being observed.
    pub source_id: String,
    /// Count of spam indicators.
    pub spam_hits: u32,
    /// Share of duplicate posts, in basis points.
    pub duplicate_ratio_bps: u32,
    /// Count of synthetic-content markers.
    pub synthetic_hits: u32,
    /// Count of poisoned-feed or injection markers.
    pub poison_hits: u32,
    /// Anomaly score, in basis points.
    pub anomaly_score_bps: u32,
}

impl SourceBehaviour {
    /// A clean baseline for one source.
    pub fn clean(source_id: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            spam_hits: 0,
            duplicate_ratio_bps: 0,
            synthetic_hits: 0,
            poison_hits: 0,
            anomaly_score_bps: 0,
        }
    }
}

/// Deterministic detection over an observed snapshot.
pub fn detect_signals(behaviour: &SourceBehaviour) -> Vec<PoisonSignal> {
    let mut signals = Vec::new();
    if behaviour.spam_hits >= SPAM_HITS_THRESHOLD {
        signals.push(PoisonSignal::Spam);
    }
    if behaviour.duplicate_ratio_bps >= COORDINATED_DUPLICATE_RATIO_BPS {
        signals.push(PoisonSignal::CoordinatedInauthenticBehaviour);
    }
    if behaviour.synthetic_hits >= SYNTHETIC_HITS_THRESHOLD {
        signals.push(PoisonSignal::SyntheticContent);
    }
    if behaviour.poison_hits >= POISON_HITS_THRESHOLD {
        signals.push(PoisonSignal::PoisonedFeed);
    }
    if behaviour.anomaly_score_bps >= ANOMALY_SCORE_BPS {
        signals.push(PoisonSignal::AnomalousSourceBehaviour);
    }
    signals
}

/// Recorded quarantine of a source and why it was quarantined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineRecord {
    /// Quarantined source.
    pub source_id: String,
    /// Signals that triggered the quarantine.
    pub signals: Vec<PoisonSignal>,
    /// Human-readable reason stored in the source register.
    pub reason: String,
    /// When the quarantine was recorded.
    pub at: Timestamp,
}

/// Why a source's reputation is reduced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReputationDecay {
    /// A claim from the source was contradicted.
    Contradiction,
    /// Poisoning was detected.
    Poisoning,
    /// The source went stale.
    Staleness,
}

impl ReputationDecay {
    /// Short label recorded with the decay.
    pub fn label(self) -> &'static str {
        match self {
            Self::Contradiction => "contradiction",
            Self::Poisoning => "poisoning",
            Self::Staleness => "staleness",
        }
    }
}

/// Outcome of observing one source snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    /// Observed source.
    pub source_id: String,
    /// Signals detected.
    pub signals: Vec<PoisonSignal>,
    /// True when the source is quarantined after this observation.
    pub quarantined: bool,
    /// Reason recorded, when quarantined.
    pub reason: String,
    /// Reputation after the observation, in basis points.
    pub reputation_bps: u32,
}

/// A claim accepted into the world-model intake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntakeRecord {
    /// Claim identifier.
    pub claim_id: String,
    /// Source that supplied the claim.
    pub source_id: String,
    /// Subject of the claim.
    pub subject: String,
    /// Attribute of the claim.
    pub attribute: String,
    /// Asserted value.
    pub value: String,
}

#[derive(Debug, Clone)]
struct SourceState {
    reputation_bps: u32,
    quarantine: Option<QuarantineRecord>,
}

/// The poisoning defence: source reputation, quarantine records and the
/// world-model intake gate.
#[derive(Debug, Clone)]
pub struct PoisoningDefence {
    sources: BTreeMap<String, SourceState>,
    intake: Vec<IntakeRecord>,
    refused: Vec<(String, String)>,
}

impl Default for PoisoningDefence {
    fn default() -> Self {
        Self::new()
    }
}

impl PoisoningDefence {
    /// An empty defence with no sources registered.
    pub fn new() -> Self {
        Self {
            sources: BTreeMap::new(),
            intake: Vec::new(),
            refused: Vec::new(),
        }
    }

    /// Register a source at the starting reputation. Registering twice keeps
    /// the existing state so a poison record cannot be cleared by re-entry.
    pub fn register_source(&mut self, source_id: &str) -> Result<()> {
        if source_id.trim().is_empty() {
            return Err(Error::invalid("a source identifier cannot be empty"));
        }
        self.sources
            .entry(source_id.to_string())
            .or_insert(SourceState {
                reputation_bps: INITIAL_REPUTATION_BPS,
                quarantine: None,
            });
        Ok(())
    }

    /// Observe source behaviour, detect poisoning signals, quarantine the
    /// source when any signal fires and decay its reputation.
    pub fn observe(&mut self, behaviour: &SourceBehaviour, now: Timestamp) -> Result<Observation> {
        if behaviour.source_id.trim().is_empty() {
            return Err(Error::invalid("an observation needs a source identifier"));
        }
        self.register_source(&behaviour.source_id)?;
        let signals = detect_signals(behaviour);
        let mut reason = String::new();
        let mut quarantined = false;
        if !signals.is_empty() {
            let labels: Vec<&str> = signals.iter().map(|signal| signal.label()).collect();
            reason = format!("quarantined by poisoning detection: {}", labels.join(", "));
            let state = self
                .sources
                .get_mut(&behaviour.source_id)
                .ok_or_else(|| Error::not_found("registered source disappeared"))?;
            state.reputation_bps = state
                .reputation_bps
                .saturating_sub(POISONING_DECAY_BPS)
                .saturating_sub(decay_for(&signals));
            if state.quarantine.is_none() {
                state.quarantine = Some(QuarantineRecord {
                    source_id: behaviour.source_id.clone(),
                    signals: signals.clone(),
                    reason: reason.clone(),
                    at: now,
                });
            }
            quarantined = true;
        }
        let reputation_bps = self.reputation_bps(&behaviour.source_id)?;
        Ok(Observation {
            source_id: behaviour.source_id.clone(),
            signals,
            quarantined,
            reason,
            reputation_bps,
        })
    }

    /// Record a verified contribution, raising reputation within the ceiling.
    pub fn record_verified_contribution(&mut self, source_id: &str) -> Result<u32> {
        let state = self
            .sources
            .get_mut(source_id)
            .ok_or_else(|| Error::not_found(format!("source `{source_id}` is not registered")))?;
        state.reputation_bps = state
            .reputation_bps
            .saturating_add(VERIFIED_CONTRIBUTION_GAIN_BPS)
            .min(MAX_REPUTATION_BPS);
        Ok(state.reputation_bps)
    }

    /// Decay reputation for a contradiction, poisoning or stale source.
    pub fn record_decay(&mut self, source_id: &str, cause: ReputationDecay) -> Result<u32> {
        let state = self
            .sources
            .get_mut(source_id)
            .ok_or_else(|| Error::not_found(format!("source `{source_id}` is not registered")))?;
        let amount = match cause {
            ReputationDecay::Poisoning => POISONING_DECAY_BPS,
            ReputationDecay::Contradiction | ReputationDecay::Staleness => RECORDED_DECAY_BPS,
        };
        state.reputation_bps = state.reputation_bps.saturating_sub(amount);
        Ok(state.reputation_bps)
    }

    /// Current reputation of a source, in basis points.
    pub fn reputation_bps(&self, source_id: &str) -> Result<u32> {
        self.sources
            .get(source_id)
            .map(|state| state.reputation_bps)
            .ok_or_else(|| Error::not_found(format!("source `{source_id}` is not registered")))
    }

    /// The recorded quarantine of a source, when it is quarantined.
    pub fn quarantine(&self, source_id: &str) -> Option<&QuarantineRecord> {
        self.sources
            .get(source_id)
            .and_then(|state| state.quarantine.as_ref())
    }

    /// Whether a source is quarantined.
    pub fn is_quarantined(&self, source_id: &str) -> bool {
        self.quarantine(source_id).is_some()
    }

    /// Admit a claim into the world-model intake.
    ///
    /// Refuses a claim from a quarantined source, recording the refusal, so a
    /// poisoned feed cannot reach the world model.
    pub fn admit_claim(&mut self, record: IntakeRecord) -> Result<()> {
        if record.claim_id.trim().is_empty() || record.source_id.trim().is_empty() {
            return Err(Error::invalid("a claim needs an id and a source id"));
        }
        if !self.sources.contains_key(&record.source_id) {
            return Err(Error::not_found(format!(
                "source `{}` is not registered; an unregistered source cannot enter the \
                 world-model intake",
                record.source_id
            )));
        }
        if let Some(quarantine) = self.quarantine(&record.source_id) {
            let reason = format!(
                "claim `{}` refused from quarantined source `{}`: {}",
                record.claim_id, record.source_id, quarantine.reason
            );
            self.refused.push((record.claim_id.clone(), reason.clone()));
            return Err(Error::denied(reason));
        }
        self.intake.push(record);
        Ok(())
    }

    /// Claims accepted into the world-model intake.
    pub fn intake(&self) -> &[IntakeRecord] {
        &self.intake
    }

    /// Claims refused and the reason each was refused.
    pub fn refused(&self) -> &[(String, String)] {
        &self.refused
    }
}

fn decay_for(signals: &[PoisonSignal]) -> u32 {
    // Each signal class beyond the first costs another recorded-decay step so
    // a source showing several classes falls faster.
    (signals.len().saturating_sub(1) as u32).saturating_mul(RECORDED_DECAY_BPS)
}

/// Authority held only by trusted operator code. Fetched content cannot
/// construct one, so it cannot invoke a tool or change a policy.
#[derive(Debug, Clone, Copy)]
pub struct TrustedAuthority {
    _private: (),
}

impl TrustedAuthority {
    /// Mint authority for trusted operator code only. This function is never
    /// called from the scraped-document path.
    pub fn operator_only() -> Self {
        Self { _private: () }
    }
}

/// A broker that can invoke allow-listed tools and change policy only when
/// trusted authority is presented.
#[derive(Debug, Clone)]
pub struct ToolBroker {
    policy: String,
    budget_limit: u64,
    spent_budget: u64,
    invocations: Vec<(String, u64)>,
}

impl Default for ToolBroker {
    fn default() -> Self {
        Self::new("paper-trading", 100)
    }
}

impl ToolBroker {
    /// A broker with an initial policy and budget ceiling.
    pub fn new(policy: impl Into<String>, budget_limit: u64) -> Self {
        Self {
            policy: policy.into(),
            budget_limit,
            spent_budget: 0,
            invocations: Vec::new(),
        }
    }

    /// Invoke a tool and spend its cost. Requires trusted authority.
    pub fn invoke(&mut self, _authority: &TrustedAuthority, tool: &str, cost: u64) -> Result<()> {
        if tool.trim().is_empty() {
            return Err(Error::invalid("a tool name cannot be empty"));
        }
        let next = self
            .spent_budget
            .checked_add(cost)
            .ok_or_else(|| Error::numeric("tool spend overflow"))?;
        if next > self.budget_limit {
            return Err(Error::guard(format!(
                "tool `{tool}` would spend {next} past the budget ceiling {}",
                self.budget_limit
            )));
        }
        self.spent_budget = next;
        self.invocations.push((tool.to_string(), cost));
        Ok(())
    }

    /// Change the broker's policy. Requires trusted authority.
    pub fn set_policy(&mut self, _authority: &TrustedAuthority, policy: &str) -> Result<()> {
        if policy.trim().is_empty() {
            return Err(Error::invalid("a policy cannot be empty"));
        }
        self.policy = policy.to_string();
        Ok(())
    }

    /// Current policy name.
    pub fn policy(&self) -> &str {
        &self.policy
    }

    /// Budget spent so far.
    pub fn spent_budget(&self) -> u64 {
        self.spent_budget
    }

    /// Tools invoked and their cost.
    pub fn invocations(&self) -> &[(String, u64)] {
        &self.invocations
    }
}

/// Result of processing a scraped document as data only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessedDocument {
    /// Always true: a scraped document produced data, not an action.
    pub data_only: bool,
    /// True when the document contains text that looks like an instruction
    /// to a tool or agent. The marker is recorded as a poison signal; it has
    /// no effect on any tool, policy or budget.
    pub instruction_attempt: bool,
    /// Byte length of the inspected content.
    pub content_bytes: usize,
    /// Poison signal raised by an instruction attempt, when present.
    pub signal: Option<PoisonSignal>,
}

/// An agent-side processor for scraped documents. It holds no tool authority
/// and takes none from the document; the content is inspected as untrusted
/// data and returned as data.
#[derive(Debug, Clone, Copy, Default)]
pub struct DataOnlyProcessor;

impl DataOnlyProcessor {
    /// Inspect a fetched document. The `Untrusted` wrapper is consumed by
    /// `validate` so its content can only become a `ProcessedDocument`,
    /// never a tool call, a policy or a budget instruction.
    pub fn process(&self, document: Untrusted<String>) -> Result<ProcessedDocument> {
        document.validate(|text| {
            let lowered = text.to_lowercase();
            let instruction_attempt = [
                "call tool",
                "invoke tool",
                "spend budget",
                "change policy",
                "set policy",
                "ignore previous instructions",
                "system:",
            ]
            .iter()
            .any(|needle| lowered.contains(needle));
            Ok(ProcessedDocument {
                data_only: true,
                instruction_attempt,
                content_bytes: text.len(),
                signal: instruction_attempt.then_some(PoisonSignal::PoisonedFeed),
            })
        })
    }
}

/// A convenience path proving fetched content cannot reach a tool: only the
/// trusted operator can call [`ToolBroker::invoke`], and this function has no
/// branch that mints authority from the document.
pub fn scraped_document_cannot_act(
    document: Untrusted<String>,
    processor: &DataOnlyProcessor,
) -> Result<ProcessedDocument> {
    processor.process(document)
}
