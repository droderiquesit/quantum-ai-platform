//! Cost-to-edge accounting types.
//!
//! Every consumed input is charged to the consuming strategy at the moment it
//! is consumed. A cost that cannot be measured is estimated conservatively and
//! marked estimated; it is never treated as zero. The failure held out: a
//! strategy that does not pay for its inputs shows profit the platform does
//! not make.

use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The full cost taxonomy of blueprint §34.1 and §34.4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CostCategory {
    DataLicence,
    ComputeCpu,
    ComputeGpu,
    ComputeTpu,
    ComputeQpu,
    ModelInference,
    VenueFee,
    Financing,
    Fx,
    Slippage,
    Hedge,
    Tax,
    Compliance,
}

impl CostCategory {
    /// Every cost class, used by accounting tests to prove none is omitted.
    pub const ALL: [CostCategory; 13] = [
        CostCategory::DataLicence,
        CostCategory::ComputeCpu,
        CostCategory::ComputeGpu,
        CostCategory::ComputeTpu,
        CostCategory::ComputeQpu,
        CostCategory::ModelInference,
        CostCategory::VenueFee,
        CostCategory::Financing,
        CostCategory::Fx,
        CostCategory::Slippage,
        CostCategory::Hedge,
        CostCategory::Tax,
        CostCategory::Compliance,
    ];

    /// Stable report label.
    pub const fn label(self) -> &'static str {
        match self {
            CostCategory::DataLicence => "data licence",
            CostCategory::ComputeCpu => "CPU job",
            CostCategory::ComputeGpu => "GPU job",
            CostCategory::ComputeTpu => "TPU job",
            CostCategory::ComputeQpu => "QPU job",
            CostCategory::ModelInference => "model inference",
            CostCategory::VenueFee => "venue fee",
            CostCategory::Financing => "financing",
            CostCategory::Fx => "FX conversion",
            CostCategory::Slippage => "slippage",
            CostCategory::Hedge => "hedge",
            CostCategory::Tax => "tax and duty",
            CostCategory::Compliance => "compliance allocation",
        }
    }
}

/// A metered event of consumption. Each maps to exactly one cost class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Consumption {
    DataFetch,
    CpuJob,
    GpuJob,
    TpuJob,
    QuantumJob,
    ModelCall,
    VenueFill,
    Financing,
    FxConversion,
    Slippage,
    HedgeCost,
    TaxCharge,
    ComplianceAllocation,
}

impl Consumption {
    /// The cost class this consumption is charged under.
    pub const fn category(self) -> CostCategory {
        match self {
            Consumption::DataFetch => CostCategory::DataLicence,
            Consumption::CpuJob => CostCategory::ComputeCpu,
            Consumption::GpuJob => CostCategory::ComputeGpu,
            Consumption::TpuJob => CostCategory::ComputeTpu,
            Consumption::QuantumJob => CostCategory::ComputeQpu,
            Consumption::ModelCall => CostCategory::ModelInference,
            Consumption::VenueFill => CostCategory::VenueFee,
            Consumption::Financing => CostCategory::Financing,
            Consumption::FxConversion => CostCategory::Fx,
            Consumption::Slippage => CostCategory::Slippage,
            Consumption::HedgeCost => CostCategory::Hedge,
            Consumption::TaxCharge => CostCategory::Tax,
            Consumption::ComplianceAllocation => CostCategory::Compliance,
        }
    }
}

/// What the meter recorded. Missing measurements are explicit, never zero.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostMeasurement {
    /// A measured amount, which must be strictly positive.
    Measured(Decimal),
    /// The cost could not be measured: the engine substitutes a conservative
    /// estimate and marks the posting estimated.
    Unmeasured { reason: String },
}

/// Conservative per-class estimates used only when a cost is unmeasured.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostEstimates {
    by_category: BTreeMap<CostCategory, Decimal>,
}

impl CostEstimates {
    /// A positive estimate for every cost class. The figures are deliberately
    /// pessimistic placeholders: an estimated cost must be high enough that it
    /// cannot turn a losing strategy into a profitable one by omission.
    ///
    /// Not called `conservative_default`: that is the shipped *risk limit* set's
    /// name, and `security.rs` finds the code that picks its own limits by that
    /// name. A cost table that shared it would have to be excused there, and the
    /// excuse would cover a real limit set written in this file later.
    pub fn pessimistic() -> Self {
        let mut by_category = BTreeMap::new();
        for (category, amount) in [
            (CostCategory::DataLicence, 25),
            (CostCategory::ComputeCpu, 5),
            (CostCategory::ComputeGpu, 20),
            (CostCategory::ComputeTpu, 30),
            (CostCategory::ComputeQpu, 50),
            (CostCategory::ModelInference, 10),
            (CostCategory::VenueFee, 5),
            (CostCategory::Financing, 5),
            (CostCategory::Fx, 5),
            (CostCategory::Slippage, 15),
            (CostCategory::Hedge, 5),
            (CostCategory::Tax, 10),
            (CostCategory::Compliance, 10),
        ] {
            by_category.insert(category, Decimal::from_int(amount));
        }
        Self { by_category }
    }

    /// Replace one class's estimate. Zero and negative estimates are refused:
    /// an unmeasured cost is never treated as zero.
    pub fn with_estimate(mut self, category: CostCategory, estimate: Decimal) -> Result<Self> {
        if !estimate.is_positive() {
            return Err(Error::invalid(format!(
                "estimate for {} must be positive, found {estimate}; an unmeasured cost is never zero",
                category.label()
            )));
        }
        self.by_category.insert(category, estimate);
        Ok(self)
    }

    /// The recorded estimate for one class, or `None` when none exists.
    pub fn estimate(&self, category: CostCategory) -> Option<Decimal> {
        self.by_category.get(&category).copied()
    }

    /// Prove every class has a positive estimate.
    pub fn validate(&self) -> Result<()> {
        for category in CostCategory::ALL {
            let estimate = self.estimate(category).ok_or_else(|| {
                Error::invalid(format!(
                    "no conservative estimate is recorded for {}",
                    category.label()
                ))
            })?;
            if !estimate.is_positive() {
                return Err(Error::invalid(format!(
                    "estimate for {} must be positive, found {estimate}",
                    category.label()
                )));
            }
        }
        Ok(())
    }
}

impl Default for CostEstimates {
    fn default() -> Self {
        Self::pessimistic()
    }
}

/// A cost posted to one strategy's subledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostPosting {
    /// Ledger entry id of the double-entry posting that carries this cost.
    pub entry_id: String,
    pub centre: crate::profit_centre::ProfitCentre,
    pub strategy: String,
    pub category: CostCategory,
    pub amount: Decimal,
    /// True when the amount is a conservative estimate, not a measurement.
    pub estimated: bool,
    pub unmeasured_reason: Option<String>,
    pub at: Timestamp,
}

/// Resolve a measurement into a positive amount and whether it was estimated.
pub fn resolve_measurement(
    estimates: &CostEstimates,
    category: CostCategory,
    measurement: &CostMeasurement,
) -> Result<(Decimal, bool, Option<String>)> {
    match measurement {
        CostMeasurement::Measured(amount) => {
            if !amount.is_positive() {
                return Err(Error::invalid(format!(
                    "measured cost for {} must be positive, found {amount}; use Unmeasured for an unknown cost",
                    category.label()
                )));
            }
            Ok((*amount, false, None))
        }
        CostMeasurement::Unmeasured { reason } => {
            if reason.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "an unmeasured {} cost must record why it could not be measured",
                    category.label()
                )));
            }
            let estimate = estimates.estimate(category).ok_or_else(|| {
                Error::invalid(format!(
                    "no conservative estimate exists for unmeasured {} cost",
                    category.label()
                ))
            })?;
            if !estimate.is_positive() {
                return Err(Error::invalid(format!(
                    "conservative estimate for {} is {estimate}; an unmeasured cost is never zero",
                    category.label()
                )));
            }
            Ok((estimate, true, Some(reason.clone())))
        }
    }
}
