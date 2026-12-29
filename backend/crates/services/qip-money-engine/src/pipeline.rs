//! The strategy-to-profit pipeline and retirement rule.
//!
//! The failure held out: a strategy promoted because a model says it is good
//! or because its gross P&L looks positive, with a gate skipped, a threshold
//! hard-coded in the evaluator, or the author reviewing their own work.

use crate::profit_centre::ProfitCentre;
use qip_core::{Decimal, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The eight gates every strategy passes before it earns paper capital
/// (blueprint §34.3; live capital is not a gate, it is refused outright).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GateKind {
    Thesis,
    Evidence,
    ClassicalBaseline,
    Backtest,
    Simulation,
    PaperTrading,
    ShadowPortfolio,
    PaperCapitalGrant,
}

impl GateKind {
    /// All gates in the order the strategy passes them.
    pub const ALL: [GateKind; 8] = [
        GateKind::Thesis,
        GateKind::Evidence,
        GateKind::ClassicalBaseline,
        GateKind::Backtest,
        GateKind::Simulation,
        GateKind::PaperTrading,
        GateKind::ShadowPortfolio,
        GateKind::PaperCapitalGrant,
    ];

    /// Stable name for the record and error messages.
    pub const fn label(self) -> &'static str {
        match self {
            GateKind::Thesis => "thesis",
            GateKind::Evidence => "evidence and features",
            GateKind::ClassicalBaseline => "classical baseline",
            GateKind::Backtest => "backtest",
            GateKind::Simulation => "simulation",
            GateKind::PaperTrading => "paper trading",
            GateKind::ShadowPortfolio => "shadow portfolio",
            GateKind::PaperCapitalGrant => "paper capital grant",
        }
    }
}

/// The recorded outcome of one gate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateAssessment {
    pub gate: GateKind,
    pub criterion: String,
    pub threshold: Decimal,
    pub observed: Decimal,
    pub statistical_significance: Decimal,
    pub economic_significance: Decimal,
    /// The independent reviewer. Must not be the strategy's author.
    pub reviewer: String,
}

impl GateAssessment {
    /// Build a gate assessment with all fields named.
    pub fn new(
        gate: GateKind,
        criterion: impl Into<String>,
        observed: Decimal,
        statistical_significance: Decimal,
        economic_significance: Decimal,
        reviewer: impl Into<String>,
    ) -> Self {
        Self {
            gate,
            criterion: criterion.into(),
            threshold: Decimal::ZERO,
            observed,
            statistical_significance,
            economic_significance,
            reviewer: reviewer.into(),
        }
    }

    /// Set the gate threshold; it must match the promotion record's value.
    pub fn with_threshold(mut self, threshold: Decimal) -> Self {
        self.threshold = threshold;
        self
    }
}

/// The full record of a promotion decision. Thresholds live here, not in the
/// evaluator: changing the record changes the outcome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionRecord {
    pub strategy: String,
    pub centre: ProfitCentre,
    pub author: String,
    pub thresholds: BTreeMap<GateKind, Decimal>,
    pub min_statistical_significance: Decimal,
    pub min_economic_significance: Decimal,
    pub min_net_pnl: Decimal,
    pub gates: BTreeMap<GateKind, GateAssessment>,
}

impl PromotionRecord {
    /// Create a record with the per-gate thresholds supplied by the caller.
    pub fn new(
        strategy: impl Into<String>,
        centre: ProfitCentre,
        author: impl Into<String>,
        thresholds: BTreeMap<GateKind, Decimal>,
    ) -> Self {
        Self {
            strategy: strategy.into(),
            centre,
            author: author.into(),
            thresholds,
            min_statistical_significance: Decimal::ZERO,
            min_economic_significance: Decimal::ZERO,
            min_net_pnl: Decimal::ZERO,
            gates: BTreeMap::new(),
        }
    }

    /// Record the minimum statistical and economic significance.
    pub fn with_significance(mut self, statistical: Decimal, economic: Decimal) -> Result<Self> {
        validate_unit("statistical significance", statistical)?;
        validate_unit("economic significance", economic)?;
        self.min_statistical_significance = statistical;
        self.min_economic_significance = economic;
        Ok(self)
    }

    /// Record the minimum accepted net P&L after costs.
    pub fn with_min_net_pnl(mut self, minimum: Decimal) -> Result<Self> {
        if minimum.is_negative() {
            return Err(Error::invalid(
                "minimum accepted net P&L cannot be negative",
            ));
        }
        self.min_net_pnl = minimum;
        Ok(self)
    }

    /// Add (or replace) one gate's assessment.
    pub fn record_gate(mut self, assessment: GateAssessment) -> Self {
        self.gates.insert(assessment.gate, assessment);
        self
    }

    /// Validate every gate record and its provenance.
    ///
    /// Refuses a missing gate, an empty criterion, a reviewer who is the
    /// author, a threshold that does not come from this record, an unpassed
    /// gate, and significance below the recorded minimum.
    pub fn validate(&self) -> Result<()> {
        if self.strategy.trim().is_empty() {
            return Err(Error::invalid("promotion record must name a strategy"));
        }
        if self.author.trim().is_empty() {
            return Err(Error::invalid("promotion record must name the author"));
        }
        validate_unit(
            "minimum statistical significance",
            self.min_statistical_significance,
        )?;
        validate_unit(
            "minimum economic significance",
            self.min_economic_significance,
        )?;
        if self.min_net_pnl.is_negative() {
            return Err(Error::invalid(
                "minimum accepted net P&L cannot be negative",
            ));
        }
        for gate in GateKind::ALL {
            let recorded_threshold = self.thresholds.get(&gate).copied().ok_or_else(|| {
                Error::denied(format!(
                    "promotion record for {} has no recorded threshold for the {} gate",
                    self.strategy,
                    gate.label()
                ))
            })?;
            if recorded_threshold.is_negative() {
                return Err(Error::invalid(format!(
                    "recorded threshold for the {} gate is negative: {recorded_threshold}",
                    gate.label()
                )));
            }
            let assessment = self.gates.get(&gate).ok_or_else(|| {
                Error::denied(format!(
                    "strategy {} skipped the {} gate; every gate is mandatory",
                    self.strategy,
                    gate.label()
                ))
            })?;
            if assessment.gate != gate {
                return Err(Error::invalid(format!(
                    "gate record for {} names a different gate: {:?}",
                    gate.label(),
                    assessment.gate
                )));
            }
            if assessment.criterion.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "the {} gate of {} has no recorded criterion",
                    gate.label(),
                    self.strategy
                )));
            }
            if assessment.reviewer.trim().is_empty() {
                return Err(Error::denied(format!(
                    "the {} gate of {} has no reviewer",
                    gate.label(),
                    self.strategy
                )));
            }
            if assessment.reviewer.trim() == self.author.trim() {
                return Err(Error::denied(format!(
                    "the {} gate of {} was reviewed by its author {}; review must be independent",
                    gate.label(),
                    self.strategy,
                    self.author
                )));
            }
            if assessment.threshold != recorded_threshold {
                return Err(Error::denied(format!(
                    "the {} gate of {} used threshold {} but the promotion record says {}; thresholds come from the record, not constants",
                    gate.label(),
                    self.strategy,
                    assessment.threshold,
                    recorded_threshold
                )));
            }
            if assessment.observed < recorded_threshold {
                return Err(Error::denied(format!(
                    "the {} gate of {} observed {} below the recorded threshold {}",
                    gate.label(),
                    self.strategy,
                    assessment.observed,
                    recorded_threshold
                )));
            }
            validate_unit(
                &format!("statistical significance of the {} gate", gate.label()),
                assessment.statistical_significance,
            )?;
            validate_unit(
                &format!("economic significance of the {} gate", gate.label()),
                assessment.economic_significance,
            )?;
            if assessment.statistical_significance < self.min_statistical_significance {
                return Err(Error::denied(format!(
                    "the {} gate of {} has statistical significance {} below the recorded minimum {}",
                    gate.label(),
                    self.strategy,
                    assessment.statistical_significance,
                    self.min_statistical_significance
                )));
            }
            if assessment.economic_significance < self.min_economic_significance {
                return Err(Error::denied(format!(
                    "the {} gate of {} has economic significance {} below the recorded minimum {}",
                    gate.label(),
                    self.strategy,
                    assessment.economic_significance,
                    self.min_economic_significance
                )));
            }
        }
        Ok(())
    }
}

/// The promotion decision when every gate and the net-profit rule pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PromotionVerdict {
    Promoted {
        strategy: String,
        centre: ProfitCentre,
        net_pnl: Decimal,
    },
}

/// Evaluate promotion. Gate validation runs first, then the net-profit rule:
/// a strategy with positive gross P&L and negative net P&L after charged costs
/// is refused even when every other gate passed.
pub fn evaluate_promotion(
    record: &PromotionRecord,
    gross_pnl: Decimal,
    net_pnl: Decimal,
) -> Result<PromotionVerdict> {
    record.validate()?;
    if net_pnl.is_negative() && gross_pnl.is_positive() {
        return Err(Error::denied(format!(
            "strategy {} has positive gross P&L {gross_pnl} but negative net P&L {net_pnl} after all costs; a losing strategy is not promoted",
            record.strategy
        )));
    }
    if !net_pnl.is_positive() {
        return Err(Error::denied(format!(
            "strategy {} has net P&L {net_pnl} after all costs; promotion requires positive net profit",
            record.strategy
        )));
    }
    if net_pnl < record.min_net_pnl {
        return Err(Error::denied(format!(
            "strategy {} has net P&L {net_pnl} below the recorded minimum {}",
            record.strategy, record.min_net_pnl
        )));
    }
    Ok(PromotionVerdict::Promoted {
        strategy: record.strategy.clone(),
        centre: record.centre,
        net_pnl,
    })
}

/// The retirement verdict for a strategy's measured gross and net P&L.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetireVerdict {
    Keep,
    Retire { reason: String },
}

/// Retire a strategy whose net P&L after all costs is negative, including the
/// gross-positive case the gross figure hides.
pub fn evaluate_retirement(strategy: &str, gross_pnl: Decimal, net_pnl: Decimal) -> RetireVerdict {
    if net_pnl.is_negative() {
        let hidden = if gross_pnl.is_positive() {
            format!(" (gross P&L {gross_pnl} hid the loss)")
        } else {
            String::new()
        };
        RetireVerdict::Retire {
            reason: format!(
                "strategy {strategy} has net P&L {net_pnl} after all costs{hidden}; retired by the losing-strategy rule"
            ),
        }
    } else {
        RetireVerdict::Keep
    }
}

fn validate_unit(name: &str, value: Decimal) -> Result<()> {
    if value.is_negative() || value > Decimal::ONE {
        return Err(Error::invalid(format!(
            "{name} must be between 0 and 1, found {value}"
        )));
    }
    Ok(())
}
