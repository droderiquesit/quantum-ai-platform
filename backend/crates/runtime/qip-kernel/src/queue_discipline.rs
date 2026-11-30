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
//! since that opportunity was last refreshed or last re-queued (decision 24
//! as amended on 2026-11-29). A declined opportunity is eligible again in
//! either of two ways:
//!
//! - DISCOVER detects the same instrument again with different evidence (a
//!   new z or sample size from some detector), and the opportunity's
//!   evidence is refreshed to that detection. It keeps its identity and its
//!   time to live.
//! - Every other live opportunity has been asked once since it was
//!   declined. So the eligible set is worked round-robin, and a lone live
//!   opportunity is asked every cycle, exactly as before decision 24. The
//!   amendment is why: on the committed tape the stored anomaly does not
//!   change while the panel's findings do, and a question that waited only
//!   for a re-detection lost the approval the panel later reached on it.
//!
//! Nothing that decides whether to trade is touched: the 0.5 bar,
//! `Anomaly::confidence`, the claim each anomaly maps to, the panel, every
//! limit, refusal, gate and kill switch. Only the order of the questions.
//!
//! Every asking (as `Declined` or `Kept`) and every refresh is journaled, so
//! a replay of the log can say which question REASON was free to ask on
//! each cycle.

use qip_core::Timestamp;
use qip_events::{EventBody, Topic};
use qip_opportunity_engine::opportunity::Opportunity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;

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
    /// REASON asked the question and approved a thesis on it. Journaled
    /// beside every decline, so the log holds every asking and a replay can
    /// work out the round-robin's turns from it alone.
    Kept,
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
            QueueAction::Kept => "kept",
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

/// Whether REASON may ask `id` this cycle under decision 24 as amended.
///
/// `declined` is whether `id` is declined and not since refreshed. `asked_at`
/// is the sequence number of each live opportunity's latest asking. `live`
/// is every live queued opportunity's id. A question not declined is
/// eligible. A declined one is eligible once every *other* live opportunity
/// has been asked after it was, which with no other live opportunity is at
/// once.
pub fn is_eligible<'a>(
    id: &str,
    declined: bool,
    asked_at: &BTreeMap<String, u64>,
    live: impl IntoIterator<Item = &'a str>,
) -> bool {
    if !declined {
        return true;
    }
    let Some(mine) = asked_at.get(id) else {
        return true;
    };
    live.into_iter()
        .filter(|other| *other != id)
        .all(|other| asked_at.get(other).is_some_and(|theirs| theirs > mine))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The head declined and two others live: the round-robin returns to
    /// the head on the third asking, and not before.
    ///
    /// Mutation: making a declined question eligible only by refresh
    /// (returning `!declined`) never returns to the head, and the asking
    /// order below stops at `["a", "b", "c"]`.
    #[test]
    fn a_declined_head_is_asked_again_once_every_other_live_question_has_been_asked() {
        let live = ["a", "b", "c"];
        let mut asked_at: BTreeMap<String, u64> = BTreeMap::new();
        let mut declined: BTreeSet<&str> = BTreeSet::new();
        let mut order = Vec::new();
        for sequence in 1..=4u64 {
            // Rank order is a, b, c: the first eligible in that order is asked.
            let next = live
                .iter()
                .copied()
                .find(|id| is_eligible(id, declined.contains(id), &asked_at, live.iter().copied()));
            let Some(next) = next else { break };
            order.push(next);
            asked_at.insert(next.to_string(), sequence);
            // Every asking here is declined: nothing is approved and nothing
            // is refreshed, so only the round-robin can bring one back.
            declined.insert(next);
        }
        assert_eq!(order, vec!["a", "b", "c", "a"]);
    }

    /// A lone live question is asked every cycle, as before decision 24.
    #[test]
    fn a_lone_declined_question_is_eligible_at_once() {
        let asked_at = BTreeMap::from([("a".to_string(), 7u64)]);
        assert!(is_eligible("a", true, &asked_at, ["a"]));
        assert!(
            !is_eligible("a", true, &asked_at, ["a", "b"]),
            "a declined question with an unasked rival must wait for it"
        );
    }
}
