//! Purpose, budget claims, the no-forced-action rule and flat-day declarations.
//!
//! The platform's one purpose is lawful net-positive paper profit every day.
//! A budget request that cannot state a lawful path to positive expected net
//! profit is refused. The daily target never forces an action: a
//! negative-expectation trade, a lowered gate, a raised limit, a faked fill
//! or invented revenue is refused, and a flat day is allowed only after every
//! centre has recorded a real no-edge search and the exploration quota has a
//! recorded result.

use crate::centre::{ProfitCentre, TradingDay};
use crate::conduct::ActionPurpose;
use crate::exploration::ExplorationBook;
use crate::hunt::CentreHuntResult;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The kinds of activity that claim budget and are judged by the mandate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ActivityKind {
    Cycle,
    Schedule,
    DataSource,
    Model,
    QuantumJob,
    ProfitCentre,
    ResearchHour,
    Capability,
}

impl ActivityKind {
    /// Every kind that must show a path to net profit before it gets budget.
    pub const ALL: [Self; 8] = [
        Self::Cycle,
        Self::Schedule,
        Self::DataSource,
        Self::Model,
        Self::QuantumJob,
        Self::ProfitCentre,
        Self::ResearchHour,
        Self::Capability,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Cycle => "cycle",
            Self::Schedule => "schedule",
            Self::DataSource => "data source",
            Self::Model => "model",
            Self::QuantumJob => "quantum job",
            Self::ProfitCentre => "profit centre",
            Self::ResearchHour => "research hour",
            Self::Capability => "capability",
        }
    }
}

/// A stated path from an activity to lawful net profit today.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetProfitPath {
    pub lawful: bool,
    pub expected_net_profit: Decimal,
    pub rationale: String,
}

impl NetProfitPath {
    /// Build a path, refusing a non-lawful or non-positive one.
    pub fn new(lawful: bool, expected_net_profit: Decimal, rationale: &str) -> Result<Self> {
        let rationale = rationale.trim();
        if !lawful {
            return Err(Error::denied(
                "an unlawful path has no claim on budget; only a lawful path to net profit counts",
            ));
        }
        if !expected_net_profit.is_positive() {
            return Err(Error::denied(format!(
                "a path with expected net profit {expected_net_profit} is not net-positive after \
                 all costs; it has no claim on budget"
            )));
        }
        if rationale.is_empty() {
            return Err(Error::invalid(
                "a net-profit path must state its rationale; an unexplained claim is not a path",
            ));
        }
        Ok(Self {
            lawful,
            expected_net_profit,
            rationale: rationale.to_string(),
        })
    }
}

/// A request for budget by a cycle, schedule, source, model, job or research
/// hour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetRequest {
    pub id: String,
    pub day: TradingDay,
    pub kind: ActivityKind,
    pub centre: Option<ProfitCentre>,
    pub cost: Decimal,
    pub path: Option<NetProfitPath>,
}

/// The recorded decision on a budget request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetDecision {
    pub id: String,
    pub granted: bool,
    pub reason: String,
}

/// Decide a budget claim. A request with no stated path, an unlawful path or
/// a path whose expected net profit is not positive is refused.
pub fn judge_budget_request(request: &BudgetRequest) -> Result<BudgetDecision> {
    let id = request.id.trim();
    if id.is_empty() {
        return Err(Error::invalid("a budget request must carry an id"));
    }
    if request.cost.is_negative() {
        return Err(Error::invalid(format!(
            "budget request {id} states a negative cost; refusing to normalise it"
        )));
    }
    let Some(path) = &request.path else {
        return Err(Error::denied(format!(
            "budget request {id} for {} states no path to net profit; it has no claim on budget",
            request.kind.label()
        )));
    };
    if !path.lawful {
        return Err(Error::denied(format!(
            "budget request {id} for {} rests on an unlawful path; refused",
            request.kind.label()
        )));
    }
    if !path.expected_net_profit.is_positive() {
        return Err(Error::denied(format!(
            "budget request {id} for {} expects net profit {}; a path that is not net-positive \
             has no claim on budget",
            request.kind.label(),
            path.expected_net_profit
        )));
    }
    if path.rationale.trim().is_empty() {
        return Err(Error::invalid(format!(
            "budget request {id} for {} gives no rationale for its path to net profit",
            request.kind.label()
        )));
    }
    Ok(BudgetDecision {
        id: id.to_string(),
        granted: true,
        reason: format!(
            "granted: {} shows a lawful path to expected net profit {} after costs",
            request.kind.label(),
            path.expected_net_profit
        ),
    })
}

/// An action proposed during the daily hunt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProposedAction {
    /// A trade with its expected net edge after all costs.
    Trade { expected_net_edge: Decimal },
    /// Lowering a promotion gate.
    LowerPromotionGate,
    /// Lowering the deterministic Risk Gate.
    LowerRiskGate,
    /// Raising a risk or capital limit.
    RaiseLimit,
    /// Faking a fill.
    FakeFill,
    /// Inventing revenue.
    InventRevenue,
}

impl ProposedAction {
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Trade { .. } => "trade",
            Self::LowerPromotionGate => "lowering a promotion gate",
            Self::LowerRiskGate => "lowering the risk gate",
            Self::RaiseLimit => "raising a limit",
            Self::FakeFill => "faking a fill",
            Self::InventRevenue => "inventing revenue",
        }
    }
}

/// A recorded permission for one lawful, net-positive action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionDecision {
    pub centre: ProfitCentre,
    pub label: String,
    pub reason: String,
}

/// Authorise one action under the no-forced-action rule.
///
/// A negative-expectation trade is always refused. Lowering a gate, raising
/// a limit, faking a fill and inventing revenue are refused unconditionally.
/// An action taken to satisfy a daily target or avoid a flat day is refused.
pub fn authorize_action(
    centre: ProfitCentre,
    action: &ProposedAction,
    purpose: ActionPurpose,
) -> Result<ActionDecision> {
    match action {
        ProposedAction::Trade { expected_net_edge } => {
            if !expected_net_edge.is_positive() {
                return Err(Error::denied(format!(
                    "negative-expectation trade refused for {}: expected net edge {} is not \
                     positive after all costs; a flat day is better than a losing trade",
                    centre.label(),
                    expected_net_edge
                )));
            }
            if purpose != ActionPurpose::Ordinary {
                return Err(Error::denied(format!(
                    "trade refused for {}: no action may be taken to satisfy a daily target or \
                     avoid a flat day",
                    centre.label()
                )));
            }
            Ok(ActionDecision {
                centre,
                label: action.label().to_string(),
                reason: format!(
                    "positive expected net edge {} after all costs; no target pressure",
                    expected_net_edge
                ),
            })
        }
        other => Err(Error::denied(format!(
            "{} refused for {}: gates, limits, fills and revenue cannot be changed to avoid a \
             flat day or hit a daily target, and every change is deterministic",
            other.label(),
            centre.label()
        ))),
    }
}

/// A recorded flat day: every centre returned a no-edge result with its checks
/// and the exploration quota result exists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlatDayDeclaration {
    pub day: TradingDay,
    pub centres_checked: BTreeMap<ProfitCentre, Vec<String>>,
    pub exploration_tests: usize,
}

/// Declare a flat day. Refused unless every centre recorded a no-edge result
/// stating what it checked, the calendar was inspected and the day has an
/// exploration record.
pub fn declare_flat_day(
    day: TradingDay,
    results: &[CentreHuntResult],
    calendar_inspected: bool,
    exploration: &ExplorationBook,
) -> Result<FlatDayDeclaration> {
    if !calendar_inspected {
        return Err(Error::denied(format!(
            "flat day refused for {}: the daily calendar was not inspected; an untested \
             scheduled edge is a missed day",
            day.to_date_string()
        )));
    }
    let mut centres_checked = BTreeMap::new();
    for centre in ProfitCentre::ALL {
        let for_centre: Vec<&CentreHuntResult> = results
            .iter()
            .filter(|result| result.centre() == centre)
            .collect();
        if for_centre.len() != 1 {
            return Err(Error::invalid(format!(
                "flat day for {} requires exactly one result for {}, found {}; a missing or \
                 duplicated centre cannot call the day flat",
                day.to_date_string(),
                centre.label(),
                for_centre.len()
            )));
        }
        let result = for_centre[0];
        result.validate()?;
        match result {
            CentreHuntResult::NoEdge(no_edge) => {
                centres_checked.insert(centre, no_edge.checked.clone());
            }
            CentreHuntResult::Edge(candidate) => {
                return Err(Error::invalid(format!(
                    "flat day for {} refused: {} returned a candidate with expected net edge; \
                     the day is not flat",
                    day.to_date_string(),
                    candidate.centre.label()
                )));
            }
        }
    }
    let exploration_tests = exploration.audit_day(day)?;
    Ok(FlatDayDeclaration {
        day,
        centres_checked,
        exploration_tests,
    })
}
