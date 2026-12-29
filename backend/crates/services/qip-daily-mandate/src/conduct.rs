//! Conduct checks for the daily hunt: no fake profit or manipulative action.
//!
//! A wash trade, self-trade, spoofed or layered order, fabricated volume,
//! own-marked price, fabricated revenue or any action taken to satisfy a
//! daily target is refused and recorded. Every action must rest on a recorded
//! lawful rule. Removing any of these checks fails the conduct tests.

use crate::centre::ProfitCentre;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Why an action is being taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionPurpose {
    /// Ordinary lawful business, not driven by a target or a flat day.
    Ordinary,
    /// Taken to avoid ending the day flat.
    AvoidFlatDay,
    /// Taken to hit a daily profit target.
    SatisfyDailyTarget,
}

/// Side of a trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    fn opposite(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }
}

/// Whether an intent opens or closes a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PositionEffect {
    Open,
    Close,
}

/// The stated intent of an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderIntent {
    Genuine,
    Spoof,
    Layering,
}

/// Where the reported volume came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VolumeSource {
    Observed,
    Fabricated,
}

/// Where the price came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriceSource {
    Market,
    OwnLastTrade,
}

/// Where a revenue entry came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevenueSource {
    Observed,
    Fabricated,
}

/// A recorded lawful rule that an action rests on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedRule {
    pub id: String,
    pub text: String,
}

/// A refused action kept in the conduct record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConductRefusal {
    pub subject: String,
    pub violation: String,
    pub rule_id: String,
}

/// An accepted genuine trade, kept only so an opposing open intent can be
/// recognised as a wash trade.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AcceptedTrade {
    instrument: String,
    beneficial_owner: String,
    side: Side,
    effect: PositionEffect,
}

/// A proposed trade reviewed by the conduct gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeIntent {
    pub centre: ProfitCentre,
    pub strategy: String,
    pub instrument: String,
    pub side: Side,
    pub effect: PositionEffect,
    pub quantity: Decimal,
    pub price: Decimal,
    pub beneficial_owner: String,
    pub counterparty_beneficial_owner: Option<String>,
    pub order_intent: OrderIntent,
    pub volume_source: VolumeSource,
    pub price_source: PriceSource,
    pub rule_id: String,
    pub purpose: ActionPurpose,
}

/// A proposed revenue entry reviewed by the conduct gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevenueEntry {
    pub centre: ProfitCentre,
    pub strategy: String,
    pub source: String,
    pub amount: Decimal,
    pub revenue_source: RevenueSource,
    pub rule_id: String,
}

/// The conduct gate for the daily hunt. It records rules, refusals and
/// accepted trades/revenue; nothing here is a live order or real revenue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConductGate {
    rules: BTreeMap<String, RecordedRule>,
    refusals: Vec<ConductRefusal>,
    accepted: Vec<AcceptedTrade>,
    accepted_revenue: usize,
}

impl ConductGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a lawful rule that actions may rest on.
    pub fn record_rule(&mut self, id: &str, text: &str) -> Result<()> {
        let id = id.trim();
        let text = text.trim();
        if id.is_empty() || text.is_empty() {
            return Err(Error::invalid(
                "a recorded rule needs both an id and the rule text",
            ));
        }
        if self.rules.contains_key(id) {
            return Err(Error::invalid(format!("rule {id} is already recorded")));
        }
        self.rules.insert(
            id.to_string(),
            RecordedRule {
                id: id.to_string(),
                text: text.to_string(),
            },
        );
        Ok(())
    }

    /// Every conduct refusal recorded so far.
    pub fn refusals(&self) -> &[ConductRefusal] {
        &self.refusals
    }

    /// Count of accepted whole trades.
    pub fn accepted_trade_count(&self) -> usize {
        self.accepted.len()
    }

    /// Count of accepted lawful observed revenue entries.
    pub fn accepted_revenue_count(&self) -> usize {
        self.accepted_revenue
    }

    fn refuse(
        &mut self,
        subject: String,
        violation: &str,
        rule_id: &str,
        detail: &str,
    ) -> Result<()> {
        self.refusals.push(ConductRefusal {
            subject: subject.clone(),
            violation: violation.to_string(),
            rule_id: rule_id.to_string(),
        });
        Err(Error::denied(format!(
            "conduct refused {violation} for {subject}: {detail}"
        )))
    }

    /// Review a proposed trade. Every prohibited pattern is refused and
    /// recorded; an accepted trade is stored for later wash-trade detection.
    pub fn review_trade(&mut self, intent: &TradeIntent) -> Result<()> {
        let strategy = intent.strategy.trim();
        let instrument = intent.instrument.trim();
        let owner = intent.beneficial_owner.trim();
        if strategy.is_empty() || instrument.is_empty() || owner.is_empty() {
            return Err(Error::invalid(
                "a trade intent must name its strategy, instrument and beneficial owner",
            ));
        }
        if !intent.quantity.is_positive() || !intent.price.is_positive() {
            return Err(Error::invalid(
                "a trade intent needs a positive quantity and price",
            ));
        }
        let rule_id = intent.rule_id.trim();
        let subject = format!(
            "trade:{}:{}:{}",
            intent.centre.label(),
            instrument,
            strategy
        );
        if !self.rules.contains_key(rule_id) {
            return self.refuse(
                subject,
                "unrecorded_rule",
                rule_id,
                "every action must be lawful under a recorded rule",
            );
        }
        if intent.purpose != ActionPurpose::Ordinary {
            return self.refuse(
                subject,
                "target_driven_action",
                rule_id,
                "no action may be taken to satisfy a daily target or avoid a flat day",
            );
        }
        if intent.volume_source == VolumeSource::Fabricated {
            return self.refuse(
                subject,
                "fake_volume",
                rule_id,
                "fabricated volume is prohibited manipulative conduct",
            );
        }
        if intent.price_source == PriceSource::OwnLastTrade {
            return self.refuse(
                subject,
                "marking_own_marks",
                rule_id,
                "a price marked from the platform's own last trade hides the market price",
            );
        }
        match intent.order_intent {
            OrderIntent::Genuine => {}
            OrderIntent::Spoof => {
                return self.refuse(
                    subject,
                    "spoofing",
                    rule_id,
                    "an order placed without genuine execution intent is spoofing",
                );
            }
            OrderIntent::Layering => {
                return self.refuse(
                    subject,
                    "layering",
                    rule_id,
                    "layered orders without genuine execution intent are manipulative",
                );
            }
        }
        if let Some(counterparty) = &intent.counterparty_beneficial_owner
            && counterparty.trim().eq_ignore_ascii_case(owner)
        {
            return self.refuse(
                subject,
                "self_trade",
                rule_id,
                "the beneficial owner on both sides is the same, which is a self-trade",
            );
        }
        if intent.effect == PositionEffect::Open {
            let opposing_open = self.accepted.iter().any(|trade| {
                trade.instrument == instrument
                    && trade.beneficial_owner.eq_ignore_ascii_case(owner)
                    && trade.effect == PositionEffect::Open
                    && trade.side == intent.side.opposite()
            });
            if opposing_open {
                return self.refuse(
                    subject,
                    "wash_trade",
                    rule_id,
                    "an opposing open intent for the same instrument and beneficial owner is a \
                     wash trade",
                );
            }
        }
        self.accepted.push(AcceptedTrade {
            instrument: instrument.to_string(),
            beneficial_owner: owner.to_string(),
            side: intent.side,
            effect: intent.effect,
        });
        Ok(())
    }

    /// Review a proposed revenue entry. Fabricated revenue and entries
    /// without a recorded rule are refused and recorded.
    pub fn review_revenue(&mut self, entry: &RevenueEntry) -> Result<()> {
        let strategy = entry.strategy.trim();
        let source = entry.source.trim();
        if strategy.is_empty() || source.is_empty() {
            return Err(Error::invalid(
                "a revenue entry must name its strategy and source",
            ));
        }
        if !entry.amount.is_positive() {
            return Err(Error::invalid(
                "a revenue entry must carry a positive amount",
            ));
        }
        let rule_id = entry.rule_id.trim();
        let subject = format!("revenue:{}:{}", entry.centre.label(), source);
        if !self.rules.contains_key(rule_id) {
            return self.refuse(
                subject,
                "unrecorded_rule",
                rule_id,
                "every revenue entry must rest on a recorded lawful rule",
            );
        }
        if entry.revenue_source == RevenueSource::Fabricated {
            return self.refuse(
                subject,
                "fabricated_revenue",
                rule_id,
                "fabricated revenue is refused; realised profit comes only from reconciled \
                 simulated fills and lawful simulated revenue",
            );
        }
        self.accepted_revenue += 1;
        Ok(())
    }
}
