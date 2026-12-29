//! The daily exploration quota.
//!
//! Every day tests at least one new lawful hypothesis in simulation or
//! shadow and records its result: a new source, a strategy variant, a market
//! or jurisdiction, a product or a cost reduction. The best promoted result
//! enters the strategy pipeline; a failure is recorded so it is not paid for
//! twice. A day with no exploration record fails the quota check.

use crate::centre::TradingDay;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The kinds of new lawful hypothesis the quota admits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ExplorationKind {
    NewSource,
    StrategyVariant,
    MarketOrJurisdiction,
    Product,
    CostReduction,
}

/// Where a hypothesis was tested; never a live path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TestMode {
    Simulation,
    Shadow,
}

/// The recorded result of one hypothesis test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExplorationResult {
    /// The result enters the strategy pipeline, carrying its expected net edge.
    PromotedToPipeline { expected_net_edge: Decimal },
    /// The test failed and the reason is recorded.
    Failed { reason: String },
}

/// One new hypothesis tested for a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HypothesisTest {
    pub day: TradingDay,
    pub hypothesis: String,
    pub kind: ExplorationKind,
    pub lawful: bool,
    pub mode: TestMode,
    pub result: ExplorationResult,
}

impl HypothesisTest {
    fn validate(&self) -> Result<()> {
        if self.hypothesis.trim().is_empty() {
            return Err(Error::invalid(
                "an exploration record must state the new hypothesis it tested",
            ));
        }
        if !self.lawful {
            return Err(Error::denied(format!(
                "exploration hypothesis {:?} is not lawful; it is refused and not paid for",
                self.hypothesis
            )));
        }
        match &self.result {
            ExplorationResult::PromotedToPipeline { expected_net_edge } => {
                if !expected_net_edge.is_positive() {
                    return Err(Error::invalid(format!(
                        "hypothesis {:?} is marked promoted with expected net edge {}; only a \
                         positive net edge may enter the pipeline",
                        self.hypothesis, expected_net_edge
                    )));
                }
            }
            ExplorationResult::Failed { reason } => {
                if reason.trim().is_empty() {
                    return Err(Error::invalid(format!(
                        "failed hypothesis {:?} must record why it failed so it is not paid for \
                         twice",
                        self.hypothesis
                    )));
                }
            }
        }
        Ok(())
    }
}

/// One promoted entry in the strategy pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipelineEntry {
    pub day: TradingDay,
    pub hypothesis: String,
    pub kind: ExplorationKind,
    pub expected_net_edge: Decimal,
}

/// The strategy pipeline that receives the best exploration result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyPipeline {
    entries: Vec<PipelineEntry>,
}

impl StrategyPipeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[PipelineEntry] {
        &self.entries
    }

    fn admit(&mut self, entry: PipelineEntry) {
        self.entries.push(entry);
    }
}

/// The exploration record for all days.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplorationBook {
    tests: BTreeMap<TradingDay, Vec<HypothesisTest>>,
    failed_hypotheses: BTreeSet<String>,
    seen_hypotheses: BTreeSet<String>,
}

impl ExplorationBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a new hypothesis test. Refuses an unlawful, empty, duplicate
    /// or already-failed hypothesis.
    pub fn record(&mut self, test: HypothesisTest) -> Result<()> {
        test.validate()?;
        let key = test.hypothesis.trim().to_lowercase();
        if self.failed_hypotheses.contains(&key) {
            return Err(Error::denied(format!(
                "hypothesis {:?} already failed and is recorded; it is not paid for twice",
                test.hypothesis
            )));
        }
        if self.seen_hypotheses.contains(&key) {
            return Err(Error::denied(format!(
                "hypothesis {:?} was already tested; the daily quota tests a new lawful \
                 hypothesis",
                test.hypothesis
            )));
        }
        self.seen_hypotheses.insert(key.clone());
        if matches!(test.result, ExplorationResult::Failed { .. }) {
            self.failed_hypotheses.insert(key);
        }
        self.tests.entry(test.day).or_default().push(test);
        Ok(())
    }

    /// The recorded tests for a day.
    pub fn tests_for_day(&self, day: TradingDay) -> &[HypothesisTest] {
        self.tests.get(&day).map(Vec::as_slice).unwrap_or(&[])
    }

    /// A day with no recorded hypothesis test fails the quota.
    pub fn audit_day(&self, day: TradingDay) -> Result<usize> {
        let count = self.tests_for_day(day).len();
        if count == 0 {
            return Err(Error::invalid(format!(
                "day {} has no exploration record; every day tests at least one new lawful \
                 hypothesis in simulation or shadow",
                day.to_date_string()
            )));
        }
        Ok(count)
    }

    /// Recorded failed hypotheses, so a failure is not paid for twice.
    pub fn failed_hypotheses(&self) -> &BTreeSet<String> {
        &self.failed_hypotheses
    }

    /// Promote the best promoted result for a day into the strategy pipeline.
    /// The day must have an exploration record; a day of failures promotes
    /// nothing and records no error beyond the quota audit.
    pub fn promote_best(
        &self,
        day: TradingDay,
        pipeline: &mut StrategyPipeline,
    ) -> Result<Option<PipelineEntry>> {
        self.audit_day(day)?;
        let mut best: Option<(&HypothesisTest, Decimal)> = None;
        for test in self.tests_for_day(day) {
            if let ExplorationResult::PromotedToPipeline { expected_net_edge } = &test.result {
                let replace = match best {
                    None => true,
                    Some((current, edge)) => {
                        *expected_net_edge > edge
                            || (*expected_net_edge == edge
                                && test.hypothesis.trim().to_lowercase()
                                    < current.hypothesis.trim().to_lowercase())
                    }
                };
                if replace {
                    best = Some((test, *expected_net_edge));
                }
            }
        }
        let Some((test, edge)) = best else {
            return Ok(None);
        };
        let entry = PipelineEntry {
            day,
            hypothesis: test.hypothesis.clone(),
            kind: test.kind,
            expected_net_edge: edge,
        };
        pipeline.admit(entry.clone());
        Ok(Some(entry))
    }
}
