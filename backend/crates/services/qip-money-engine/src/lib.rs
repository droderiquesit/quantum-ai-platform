//! `qip-money-engine` — the v13.0 Money Engine.
//!
//! Paper-trading only: this crate models profit-centre books, cost-to-edge
//! accounting, promotion gates, deterministic kill rules, attribution, close
//! and compounding. It never submits an order or moves real money.
//!
//! The modules are deliberately pure: no I/O, no environment reads, no clock
//! other than the `Timestamp` a caller passes in. Every refusal names the
//! failure it prevents. The profit-centre ledger is double-entry and every cent
//! is a [`qip_core::Decimal`]; gross figures are never treated as a result.
//! The enterprise books in [`books`] are separate from it: one double-entry
//! chain for each legal entity, in integer minor units of each currency.

pub mod books;
pub mod close;
pub mod compounding;
pub mod conduct;
pub mod cost;
pub mod engine;
pub mod ledger;
pub mod pipeline;
pub mod profit_centre;
pub mod risk;
pub mod tax;

pub use close::{CentreCloseStatement, CloseBook, CloseBreak, CloseCadence, CloseRecord};
pub use compounding::{CompoundingPolicy, ReinvestmentRequest};
pub use conduct::{
    Communication, ConductViolation, OrderOutcome, SimOrderSide, SimulatedFill, SimulatedOrder,
};
pub use cost::{Consumption, CostCategory, CostEstimates, CostMeasurement, CostPosting};
pub use engine::{MoneyEngine, NetProfitReport, StrategyKey, StrategyReport};
pub use ledger::{
    Account, Attribution, EntrySide, JournalEntry, Ledger, Leg, RecognisedProfit, StrategyTotals,
};
pub use pipeline::{
    GateAssessment, GateKind, PromotionRecord, PromotionVerdict, RetireVerdict, evaluate_promotion,
    evaluate_retirement,
};
pub use profit_centre::{
    CapitalGrant, CapitalIntent, CentreBook, CentreBooks, CentreLimits, ProfitCentre,
};
pub use risk::{
    Actor, KillReason, KillRecord, LimitChange, RiskBook, RiskVerdict, StrategyRiskLimits,
    StrategyRiskState,
};
pub use tax::{TaxBase, TaxBook, TaxKind, TaxPosting, TaxReport, TaxRule, TaxableEvent};
