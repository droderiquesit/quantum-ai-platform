//! `qip-daily-mandate` — the v13.0 Daily Profit Mandate.
//!
//! Paper-trading only. The platform exists to make lawful net-positive paper
//! profit every day, and to record a real search when the obvious edge is not
//! there. This crate models the daily clock, the recorded daily and rolling
//! targets, the daily hunt across the eight profit centres, the exploration
//! quota, the rule against forced action, miss and flat-day review, the
//! ledger-reconciled daily report, the daily scoreboard, daily loss budgets
//! and the conduct checks that stop fake profit.
//!
//! Every fact here is derived from append-only, double-entry simulated
//! postings or from recorded decisions. A target is a goal and is never
//! booked. A loss trip stops a centre for the day and cannot be cleared to
//! chase a target. No type in this crate submits an order, moves real money
//! or reaches the network.

pub mod centre;
pub mod clock;
pub mod conduct;
pub mod exploration;
pub mod hunt;
pub mod ledger;
pub mod mandate;
pub mod review;
pub mod risk;
pub mod scoreboard;
pub mod targets;

pub use centre::{ProfitCentre, TradingDay};
pub use ledger::{
    Account, DailyReport, Ledger, LedgerTxn, Posting, ReconciliationBreak, RecordKind, ReportBook,
    ReportReceipt,
};
pub use targets::{DailyTargets, TargetBook, TargetSet};
