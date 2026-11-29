//! REASON's queue discipline (decision 24 of
//! `docs/blueprint/owner-decisions-2026-11-28.md`, recorded under decision 9).
//!
//! REASON convenes the panel on at most one opportunity per cycle, as it
//! always has. What changed is which one. Until decision 24 it was the head
//! of the queue, and an opportunity leaves the queue only at its five-day
//! time to live, so the first question detected was asked again every cycle
//! for five days of feed time: the committed fast brain reasoned about one
//! question in 2,251 consecutive cycles, rejected it every time on the same
//! evidence, and never reached the opportunity queued behind it. A desk that
//! asks one question for five days is not sampling the market; it is stuck.
//!
//! Now REASON works the highest-ranked live opportunity it has not declined
//! on its current evidence. A declined opportunity waits until DISCOVER
//! detects the same instrument again with different evidence (a new z or
//! sample size from some detector); then its evidence is refreshed to that
//! detection and it is eligible again. It keeps its identity and its time to
//! live. Nothing that decides whether to trade is touched: the 0.5 bar,
//! `Anomaly::confidence`, the claim each anomaly maps to, the panel, every
//! limit, refusal, gate and kill switch. Only the order of the questions.
//!
//! Every decline and every refresh is journaled, so a replay of the log can
//! say which question REASON was free to ask on each cycle.

use qip_core::Timestamp;
use qip_events::{EventBody, Topic};
use qip_opportunity_engine::opportunity::Opportunity;
use serde::{Deserialize, Serialize};

/// The journal origin for [`QueueDiscipline`] records.
pub const ORIGIN: &str = "qip-kernel/queue-discipline";

/// One detector's reading behind an opportunity, as the discipline compares
/// it: two detections are the same evidence when every stamp agrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvidenceStamp {
    pub detector: String,
    pub kind: String,
    pub z_score: f64,
    pub sample_size: usize,
}

impl EvidenceStamp {
    /// The stamps of an opportunity's anomalies, in a fixed order so two
    /// detections compare equal regardless of the order a scan built them in.
    pub fn of(opportunity: &Opportunity) -> Vec<Self> {
        let mut stamps: Vec<Self> = opportunity
            .anomalies
            .iter()
            .map(|anomaly| Self {
                detector: anomaly.detector.clone(),
                kind: anomaly.kind.as_str().to_string(),
                z_score: anomaly.z_score,
                sample_size: anomaly.sample_size,
            })
            .collect();
        stamps.sort_by(|a, b| {
            a.detector
                .cmp(&b.detector)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.sample_size.cmp(&b.sample_size))
                .then_with(|| a.z_score.total_cmp(&b.z_score))
        });
        stamps
    }
}

/// What the discipline did to one queued opportunity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueAction {
    /// REASON asked the question and did not approve a thesis on it: it
    /// waits for different evidence.
    Declined,
    /// DISCOVER detected the instrument again with different evidence; the
    /// opportunity now carries that detection and is eligible again.
    Refreshed,
}

/// The journal record of one decline or refresh.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QueueDiscipline {
    pub cycle: u64,
    pub opportunity_id: String,
    /// The instrument the opportunity is about.
    pub subject: String,
    pub action: QueueAction,
    /// The evidence declined on, or refreshed to.
    pub evidence: Vec<EvidenceStamp>,
    pub at: Timestamp,
}

impl EventBody for QueueDiscipline {
    const TOPIC: Topic = Topic::OpportunityRanked;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        let action = match self.action {
            QueueAction::Declined => "declined",
            QueueAction::Refreshed => "refreshed",
        };
        Some(format!(
            "queue-discipline:{action}:{}:{}",
            self.opportunity_id, self.cycle
        ))
    }
}

/// The instrument an opportunity is about, for matching a new detection to a
/// declined one.
pub fn subject_of(opportunity: &Opportunity) -> Option<&str> {
    opportunity
        .affected_objects
        .first()
        .map(|object| object.as_str())
}

/// The index of the opportunity REASON works this cycle: the highest-ranked
/// one `eligible` admits, the earliest queued among equals. `None` when every
/// queued opportunity waits on new evidence.
pub fn next_question(
    queue: &[Opportunity],
    eligible: impl Fn(&Opportunity) -> bool,
) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (index, opportunity) in queue.iter().enumerate() {
        if !eligible(opportunity) {
            continue;
        }
        let value = opportunity.rank.value_per_cost();
        match best {
            Some((_, held)) if held >= value || value.is_nan() => {}
            _ => best = Some((index, value)),
        }
    }
    best.map(|(index, _)| index)
}
