//! Owner switches and cost ceilings for the v13.0 capabilities
//! (R13-GOV-11044, blueprint v13.0 §42.2).
//!
//! A capability with no switch and no ceiling spends money and opens egress
//! before the owner has agreed. Every v13.0 capability below starts off, has
//! its own switch id and ceiling, and turns on only when a recorded owner
//! decision is supplied. No model, agent or profit target can flip one.

use qip_core::{Decimal, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The four v13.0 capabilities that need an owner switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum V13Capability {
    CrawlerFleet,
    ModelProviders,
    QpuJobs,
    ProfitCompounding,
}

/// The switch id, default state and monthly cost ceiling of one capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilitySpec {
    pub capability: V13Capability,
    pub switch_id: &'static str,
    pub description: &'static str,
    pub default_enabled: bool,
    pub cost_ceiling_usd_per_month: Decimal,
    pub cost_ceiling_note: &'static str,
}

const fn usd(whole: i64) -> Decimal {
    Decimal::from_raw(whole as i128 * 1_000_000_000)
}

impl V13Capability {
    /// Every v13.0 capability with an owner switch.
    pub const ALL: [Self; 4] = [
        Self::CrawlerFleet,
        Self::ModelProviders,
        Self::QpuJobs,
        Self::ProfitCompounding,
    ];

    /// The capability's switch, default and ceiling.
    pub const fn spec(self) -> CapabilitySpec {
        match self {
            Self::CrawlerFleet => CapabilitySpec {
                capability: Self::CrawlerFleet,
                switch_id: "v13_crawler_fleet",
                description: "Worldwide crawler fleet and isolated scout-zone egress",
                default_enabled: false,
                cost_ceiling_usd_per_month: usd(250),
                cost_ceiling_note: "crawl compute, egress proxy and storage for manifests only",
            },
            Self::ModelProviders => CapabilitySpec {
                capability: Self::ModelProviders,
                switch_id: "v13_model_providers",
                description: "Frontier model provider and model-gateway calls",
                default_enabled: false,
                cost_ceiling_usd_per_month: usd(500),
                cost_ceiling_note: "model inference and evaluation calls across all roles",
            },
            Self::QpuJobs => CapabilitySpec {
                capability: Self::QpuJobs,
                switch_id: "v13_qpu_jobs",
                description: "Hardware QPU benchmark and research jobs",
                default_enabled: false,
                cost_ceiling_usd_per_month: usd(1000),
                cost_ceiling_note: "QPU job time, queue and benchmark runs",
            },
            Self::ProfitCompounding => CapabilitySpec {
                capability: Self::ProfitCompounding,
                switch_id: "v13_profit_compounding",
                description: "Paper-profit compounding and profit-funded research budget",
                default_enabled: false,
                cost_ceiling_usd_per_month: usd(100),
                cost_ceiling_note: "research and compute budget growth, capped by measured net \
                                    profit and never external spend",
            },
        }
    }

    /// The capability's owner-switch id.
    pub const fn switch_id(self) -> &'static str {
        self.spec().switch_id
    }
}

/// A recorded owner decision that may turn a switch on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnerDecision {
    pub decision_id: String,
    pub recorded_by: String,
    pub recorded_on: String,
}

impl OwnerDecision {
    /// Build a recorded owner decision. The fields are validated when the
    /// switch is enabled, so an empty id cannot turn anything on.
    pub fn recorded(
        decision_id: impl Into<String>,
        recorded_by: impl Into<String>,
        recorded_on: impl Into<String>,
    ) -> Self {
        Self {
            decision_id: decision_id.into(),
            recorded_by: recorded_by.into(),
            recorded_on: recorded_on.into(),
        }
    }

    fn validate(&self) -> Result<()> {
        if self.decision_id.trim().is_empty() {
            return Err(Error::invalid(
                "owner decision id is empty; enabling a v13.0 capability needs a recorded owner \
                 decision id",
            ));
        }
        if self.recorded_by.trim().is_empty() {
            return Err(Error::invalid(
                "owner decision names nobody who recorded it; record the owner and the date",
            ));
        }
        if self.recorded_on.trim().is_empty() {
            return Err(Error::invalid(
                "owner decision has no recorded date; record the owner and the date",
            ));
        }
        Ok(())
    }
}

/// One switch's current state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitySwitch {
    pub capability: V13Capability,
    pub switch_id: String,
    pub enabled: bool,
    pub cost_ceiling_usd_per_month: Decimal,
    pub cost_ceiling_note: String,
    pub enabled_by: Option<String>,
}

impl CapabilitySwitch {
    fn off(capability: V13Capability) -> Self {
        let spec = capability.spec();
        Self {
            capability,
            switch_id: spec.switch_id.to_string(),
            enabled: spec.default_enabled,
            cost_ceiling_usd_per_month: spec.cost_ceiling_usd_per_month,
            cost_ceiling_note: spec.cost_ceiling_note.to_string(),
            enabled_by: None,
        }
    }
}

/// The set of v13.0 owner switches. Constructed all-off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchBoard {
    switches: BTreeMap<V13Capability, CapabilitySwitch>,
}

impl Default for SwitchBoard {
    fn default() -> Self {
        Self::all_off()
    }
}

impl SwitchBoard {
    /// A board with every v13.0 capability off.
    pub fn all_off() -> Self {
        let switches = V13Capability::ALL
            .iter()
            .map(|capability| (*capability, CapabilitySwitch::off(*capability)))
            .collect();
        Self { switches }
    }

    /// The current state of one switch.
    pub fn state(&self, capability: V13Capability) -> Option<&CapabilitySwitch> {
        self.switches.get(&capability)
    }

    /// Whether a capability is enabled. Unknown values cannot exist.
    pub fn is_enabled(&self, capability: V13Capability) -> bool {
        self.switches
            .get(&capability)
            .is_some_and(|switch| switch.enabled)
    }

    /// Turn a capability on with a recorded owner decision. Refuses when no
    /// decision is supplied, when the decision is incomplete, or when the
    /// switch is already on.
    pub fn enable(
        &mut self,
        capability: V13Capability,
        decision: Option<&OwnerDecision>,
    ) -> Result<()> {
        let Some(decision) = decision else {
            return Err(Error::denied(format!(
                "capability {} ({}) is off by default; enabling it needs a recorded owner \
                 decision id",
                capability.switch_id(),
                capability.spec().description
            )));
        };
        decision.validate()?;
        let Some(switch) = self.switches.get_mut(&capability) else {
            return Err(Error::invalid(format!(
                "capability {} has no switch on this board",
                capability.switch_id()
            )));
        };
        if switch.enabled {
            return Err(Error::denied(format!(
                "capability {} is already enabled by {}; turn it off before enabling it again",
                switch.switch_id,
                switch
                    .enabled_by
                    .as_deref()
                    .unwrap_or("an unrecorded decision")
            )));
        }
        switch.enabled = true;
        switch.enabled_by = Some(decision.decision_id.clone());
        Ok(())
    }

    /// Roll a switch back off.
    pub fn disable(&mut self, capability: V13Capability) -> Result<()> {
        let Some(switch) = self.switches.get_mut(&capability) else {
            return Err(Error::invalid(format!(
                "capability {} has no switch on this board",
                capability.switch_id()
            )));
        };
        switch.enabled = false;
        switch.enabled_by = None;
        Ok(())
    }

    /// Prove the board covers every v13.0 capability exactly, with the
    /// expected switch ids and ceilings, and with none enabled by default.
    pub fn validate_defaults(&self) -> Result<()> {
        for capability in V13Capability::ALL {
            let spec = capability.spec();
            let Some(switch) = self.switches.get(&capability) else {
                return Err(Error::invalid(format!(
                    "owner-switch board has no entry for {}; every v13.0 capability needs its \
                     own switch",
                    spec.switch_id
                )));
            };
            if switch.switch_id != spec.switch_id {
                return Err(Error::schema(format!(
                    "switch for {:?} is named {}; the register expects {}",
                    capability, switch.switch_id, spec.switch_id
                )));
            }
            if spec.default_enabled || switch.enabled || switch.enabled_by.is_some() {
                return Err(Error::denied(format!(
                    "switch {} is on at construction; every v13.0 capability starts off",
                    spec.switch_id
                )));
            }
            if switch.cost_ceiling_usd_per_month != spec.cost_ceiling_usd_per_month
                || !switch.cost_ceiling_usd_per_month.is_positive()
            {
                return Err(Error::schema(format!(
                    "switch {} has no stated positive cost ceiling; record the ceiling before \
                     the switch exists",
                    spec.switch_id
                )));
            }
        }
        if self.switches.len() != V13Capability::ALL.len() {
            return Err(Error::schema(
                "owner-switch board holds a switch for a capability that is not v13.0",
            ));
        }
        Ok(())
    }
}
