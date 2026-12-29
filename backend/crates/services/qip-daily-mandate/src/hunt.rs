//! The daily hunt across the eight profit centres.
//!
//! Every day each centre returns either a ranked candidate with positive
//! expected net edge after all costs and available capacity, or a recorded
//! no-edge result stating what it checked. A centre may not return "nothing"
//! without an explanation. The day's calendar is inspected for scheduled
//! edges, and candidates from all eight centres are ranked by net edge per
//! unit of cost and capital.

use crate::centre::{ProfitCentre, TradingDay};
use crate::clock::{CalendarItemKind, MarketCalendar};
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A candidate edge from one profit centre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeCandidate {
    pub centre: ProfitCentre,
    pub strategy: String,
    pub description: String,
    pub expected_gross_edge: Decimal,
    pub expected_costs: Decimal,
    pub capital_required: Decimal,
    pub available_capacity: Decimal,
}

impl EdgeCandidate {
    /// Expected net edge after every cost: must be positive.
    pub fn expected_net_edge(&self) -> Result<Decimal> {
        self.expected_gross_edge
            .checked_sub(self.expected_costs)
            .ok_or_else(|| Error::numeric("candidate net-edge arithmetic overflowed"))
    }

    /// Net edge per unit of cost and capital used for ranking.
    pub fn score(&self) -> Result<Decimal> {
        let denominator = self
            .expected_costs
            .checked_add(self.capital_required)
            .ok_or_else(|| Error::numeric("candidate ranking denominator overflowed"))?;
        if !denominator.is_positive() {
            return Err(Error::invalid(format!(
                "candidate {} from {} states no cost or capital; its net edge cannot be ranked \
                 per unit of cost and capital",
                self.strategy,
                self.centre.label()
            )));
        }
        self.expected_net_edge()?
            .checked_div(denominator)
            .ok_or_else(|| Error::numeric("candidate ranking division failed"))
    }

    /// Validate the candidate: positive net edge after costs, inside capacity,
    /// and a positive cost-or-capital denominator for ranking.
    pub fn validate(&self) -> Result<()> {
        if self.strategy.trim().is_empty() {
            return Err(Error::invalid("an edge candidate must name its strategy"));
        }
        if self.description.trim().is_empty() {
            return Err(Error::invalid(format!(
                "edge candidate {} from {} has no description of the edge",
                self.strategy,
                self.centre.label()
            )));
        }
        if self.expected_costs.is_negative() || self.capital_required.is_negative() {
            return Err(Error::invalid(format!(
                "edge candidate {} from {} states a negative cost or capital requirement",
                self.strategy,
                self.centre.label()
            )));
        }
        if !self.available_capacity.is_positive() {
            return Err(Error::invalid(format!(
                "edge candidate {} from {} states no available capacity",
                self.strategy,
                self.centre.label()
            )));
        }
        if self.capital_required > self.available_capacity {
            return Err(Error::invalid(format!(
                "edge candidate {} from {} needs capital {} above available capacity {}; it \
                 cannot be taken at that size",
                self.strategy,
                self.centre.label(),
                self.capital_required,
                self.available_capacity
            )));
        }
        let net = self.expected_net_edge()?;
        if !net.is_positive() {
            return Err(Error::invalid(format!(
                "edge candidate {} from {} has expected net edge {net} after costs; a \
                 non-positive edge is not a candidate for the daily hunt",
                self.strategy,
                self.centre.label()
            )));
        }
        let _ = self.score()?;
        Ok(())
    }
}

/// A recorded no-edge result: the centre found no positive expected net edge
/// after checking the listed items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoEdgeResult {
    pub centre: ProfitCentre,
    pub checked: Vec<String>,
}

impl NoEdgeResult {
    /// A no-edge result must state at least one check and every check must be
    /// non-empty text.
    pub fn validate(&self) -> Result<()> {
        if self.checked.is_empty() {
            return Err(Error::invalid(format!(
                "{} returned an empty result with no explanation; a no-edge result must state \
                 what it checked",
                self.centre.label()
            )));
        }
        if self.checked.iter().any(|item| item.trim().is_empty()) {
            return Err(Error::invalid(format!(
                "{} returned a blank check in its no-edge result",
                self.centre.label()
            )));
        }
        Ok(())
    }
}

/// What one centre returned for the day: an edge or a recorded no-edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CentreHuntResult {
    Edge(EdgeCandidate),
    NoEdge(NoEdgeResult),
}

impl CentreHuntResult {
    pub fn centre(&self) -> ProfitCentre {
        match self {
            Self::Edge(candidate) => candidate.centre,
            Self::NoEdge(no_edge) => no_edge.centre,
        }
    }

    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Edge(candidate) => candidate.validate(),
            Self::NoEdge(no_edge) => no_edge.validate(),
        }
    }
}

/// One recorded inspection of a calendar item for a scheduled edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarInspection {
    pub item_index: usize,
    pub kind: CalendarItemKind,
    pub inspected: bool,
    pub note: String,
}

/// One ranked candidate across all centres.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedEdge {
    pub rank: usize,
    pub candidate: EdgeCandidate,
    pub expected_net_edge: Decimal,
    pub score: Decimal,
}

/// The day's hunt: one result per centre and the calendar inspection record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HuntDay {
    pub day: TradingDay,
    pub results: Vec<CentreHuntResult>,
    pub calendar_inspections: Vec<CalendarInspection>,
}

impl HuntDay {
    /// Build a hunt day and validate it against the day's calendar.
    pub fn new(
        day: TradingDay,
        results: Vec<CentreHuntResult>,
        calendar_inspections: Vec<CalendarInspection>,
        calendar: &MarketCalendar,
    ) -> Result<Self> {
        let hunt = Self {
            day,
            results,
            calendar_inspections,
        };
        hunt.validate(calendar)?;
        Ok(hunt)
    }

    /// Validate that every centre returned one valid result or a no-edge
    /// result with its checks, and that every calendar item was inspected.
    pub fn validate(&self, calendar: &MarketCalendar) -> Result<()> {
        for centre in ProfitCentre::ALL {
            let matching: Vec<&CentreHuntResult> = self
                .results
                .iter()
                .filter(|result| result.centre() == centre)
                .collect();
            if matching.len() != 1 {
                return Err(Error::invalid(format!(
                    "daily hunt for {} needs exactly one result for {}, found {}; every centre \
                     must yield a ranked candidate or a recorded no-edge result",
                    self.day.to_date_string(),
                    centre.label(),
                    matching.len()
                )));
            }
            matching[0].validate()?;
        }
        let mut seen_indexes = BTreeSet::new();
        for inspection in &self.calendar_inspections {
            if inspection.item_index >= calendar.items.len() {
                return Err(Error::invalid(format!(
                    "calendar inspection names item {} of {}",
                    inspection.item_index,
                    calendar.items.len()
                )));
            }
            if inspection.kind != calendar.items[inspection.item_index].kind {
                return Err(Error::invalid(format!(
                    "calendar inspection for item {} names {} but the item is {}",
                    inspection.item_index,
                    inspection.kind.label(),
                    calendar.items[inspection.item_index].kind.label()
                )));
            }
            seen_indexes.insert(inspection.item_index);
        }
        for (index, item) in calendar.items.iter().enumerate() {
            let Some(inspection) = self
                .calendar_inspections
                .iter()
                .find(|inspection| inspection.item_index == index)
            else {
                return Err(Error::invalid(format!(
                    "the daily calendar item {} ({}) was not inspected for a scheduled edge",
                    index,
                    item.kind.label()
                )));
            };
            if !inspection.inspected {
                return Err(Error::invalid(format!(
                    "calendar item {} ({}) is recorded as uninspected; every scheduled item \
                     must be inspected for an edge",
                    index,
                    item.kind.label()
                )));
            }
            if inspection.note.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "calendar item {} ({}) has no note saying what the inspection found",
                    index,
                    item.kind.label()
                )));
            }
        }
        Ok(())
    }

    /// Rank every edge candidate across all eight centres by net edge per
    /// unit of cost and capital.
    pub fn ranked(&self) -> Result<Vec<RankedEdge>> {
        let mut rows: Vec<(EdgeCandidate, Decimal, Decimal)> = Vec::new();
        for result in &self.results {
            if let CentreHuntResult::Edge(candidate) = result {
                candidate.validate()?;
                let net = candidate.expected_net_edge()?;
                let score = candidate.score()?;
                rows.push((candidate.clone(), net, score));
            }
        }
        rows.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| a.0.centre.cmp(&b.0.centre))
                .then_with(|| a.0.strategy.cmp(&b.0.strategy))
        });
        Ok(rows
            .into_iter()
            .enumerate()
            .map(
                |(index, (candidate, expected_net_edge, score))| RankedEdge {
                    rank: index + 1,
                    candidate,
                    expected_net_edge,
                    score,
                },
            )
            .collect())
    }
}
