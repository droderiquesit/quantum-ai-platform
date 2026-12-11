//! `qip-simulation-engine` — SIMULATE.
//!
//! Backtesting and Monte Carlo, over the scenario library `qip_contracts`
//! holds.
//!
//! The design commitment is that **look-ahead is unrepresentable**. A strategy
//! reads market data only through a [`clock::PointInTimeView`], which borrows
//! from the clock and filters every read against the current instant. Reading
//! tomorrow's price is not something a strategy has to remember not to do; it
//! is something there is no method for. Bars are keyed on close time, so a
//! daily bar stamped with today's date does not exist until the session ends.
//!
//! Three further things this refuses to let a backtest hide:
//!
//! * **The execution assumption.** A decision at time `t` executes at
//!   `t + decision_lag`, and a run that permits same-bar fills says so in its
//!   own caveats. That single assumption is the difference between most
//!   published backtests and reality.
//! * **The cost of being wrong about liquidity.** The impact model refuses to
//!   price an order beyond the participation it was calibrated for, and the
//!   rejected orders appear in the result rather than being silently filled.
//! * **The search.** [`validation::deflated_sharpe`] discounts a result for how
//!   many strategies were tried, and [`validation::PurgedSplit`] builds folds
//!   that do not leak a holding period's worth of the test set into training.
//!
//! # Putting a strategy through a market that is not behaving
//!
//! A backtest over bars answers whether a signal predicts. It cannot answer
//! whether the trade could have been done, because a bar has no depth, no
//! venue and no feed. [`market::MarketSimulator`] does: it holds a book with
//! price-time priority ([`venue::SimBook`]), executes orders against it
//! ([`execution::ExecutionReport`]), and lets any number of
//! [`conditions::MarketCondition`]s be injected on top — a flash event, a
//! depth collapse, a crossed market, a delayed or malformed feed, latency and
//! its spikes, and a venue that stops answering part way through an order.
//!
//! Two rules hold across all of it.
//!
//! * **Never more generous than reality.** Fills sweep the book and stop at
//!   the last published level; a fill can never exceed the depth showing; a
//!   crossed touch is charged at its worse side rather than read as free
//!   money. Where the simulator cannot tell, it takes the reading that costs
//!   the strategy money.
//! * **Determinism is the product.** No clock, no ambient RNG. Instants are
//!   parameters, draws come from a stream seeded on the run seed and the
//!   scope, and [`market::SimulationRun::digest`] makes "the same run" a thing
//!   a test compares byte for byte — including under injected chaos.
//!
//! # A regime model is not a result
//!
//! [`baseline::RegimeComparison`] runs regime-conditional allocation and the
//! same sizing with the regime term removed on one declared holdout, every
//! time, and reports the difference — the discipline ADR 0006 imposes on the
//! quantum path, applied to the regime path. It refuses a split that was not
//! declared before the run and a holdout that was knowable before its own
//! boundary, because a comparison whose split could be chosen afterwards is
//! unfalsifiable.

pub mod agents;
pub mod backtest;
pub mod baseline;
pub mod clock;
pub mod conditions;
pub mod costs;
pub mod crowding;
pub mod execution;
pub mod harness;
pub mod market;
pub mod montecarlo;
pub mod participants;
/// The scenario library lives in `qip_contracts::scenario` since
/// R12-CAPITAL-7204: this crate reaches `qip-strategy`, and the survival
/// kernel's tail worlds and the Hedge Brain read the library, so a library
/// held here put two alpha crates in the closure of everything that stresses
/// a book. Re-exported so `qip_simulation_engine::scenario::…` paths hold.
pub use qip_contracts::scenario;
pub mod tick_replay;
/// The overfitting corrections. Their code is `qip_numerics::validation`
/// since ADR 0386; the path here is kept so the engine's callers have one
/// name for them and nobody writes a second copy.
pub mod validation {
    pub use qip_numerics::validation::*;
}
pub mod venue;

pub use agents::{
    AgentKind, AgentRecord, Behaviour, CounterpartyAgent, FlowAction, FlowCalibration, FlowRecord,
    NOT_CALIBRATED_STATEMENT, PathObservation, PathWindow,
};
pub use backtest::{
    BacktestConfig, BacktestResult, BacktestStrategy, Backtester, RejectedOrder, SimulatedFill,
};
pub use baseline::{
    ArmResult, ComparisonPolicy, RegimeComparison, RegimeTerm, ReturnObservation, SplitDeclaration,
    size,
};
pub use clock::{ExecutionAssumptions, PointInTimeView, SimulationClock};
pub use conditions::{
    ConditionSchedule, ConditionWindow, FeedFault, MarketCondition, MessageBudget, Regime,
};
pub use costs::{CostModel, TradeCost, Unfillable};
pub use execution::{ExecutionPlan, ExecutionReport, FillSlice, FillStatus, PlanReport, SimOrder};
pub use market::{
    InstrumentSpec, MarketSimulator, MarketView, PriceSource, SimStrategy, SimulationRun,
    SyntheticMarket, mark_key,
};
pub use montecarlo::{Distribution, Generator, MonteCarlo};
pub use scenario::{
    ADVERSARIAL_SCENARIO_NAME, AdversarialSequence, AdversarialStep, CAUSAL_SCENARIO_PREFIX,
    DriverShockSizing, FactorExposure, FactorShock, PropagatedShock, STANDARD_DRIVER_SHOCK,
    Scenario, ScenarioResult, StressTester, causal_exposures, causal_scenario, standard_library,
};
pub use validation::{
    DeflatedSharpe, OverfittingReport, PurgedSplit, Split, WalkForward, assess_overfitting,
    deflated_sharpe,
};
pub use venue::{
    BookCondition, ConsumedOrder, Mark, MarkSource, RestingOrder, SimBook, SimLevel, SweepOutcome,
    VenueHealth,
};
