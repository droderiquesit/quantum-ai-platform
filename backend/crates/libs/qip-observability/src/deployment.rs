//! The keys a signal is joined on, and the OTLP body that carries them
//! (ADR 0156 §5.6, R12-OBS-7115).
//!
//! The platform's graph is joined where signals are *ingested*, not by
//! processes calling one another: the reflex, fabric and service networks are
//! unjoined, so a pull from one binary to another has no path. What makes a
//! join possible later is that every binary stamps the same three keys on
//! everything it exports: `service`, `region` and `cell`. A binary that
//! stamped only its own name would chart one process per node and leave the
//! operator to do by hand the join this row exists to remove.
//!
//! Two things live here, both pure: [`DeploymentKey`], which refuses a blank
//! or ambiguous part rather than defaulting it, and
//! [`Snapshot::to_otlp_metrics_keyed`], which puts the key on the resource and
//! adds one series saying how many of the process's series fall in each of the
//! five [`SignalClass`]es. That series is what an ingestion check queries: a
//! class is *present* on a deployment key when a binary reports a nonzero
//! count for it, and *absent* when no binary does, rather than present with
//! nothing behind it.

use crate::aiops::{EntityKey, SignalClass};
use crate::metrics::Snapshot;
use qip_core::{Error, Result};
use std::collections::BTreeMap;

/// The OTLP resource attribute carrying the region.
pub const REGION_ATTRIBUTE: &str = "qip.region";
/// The OTLP resource attribute carrying the cell.
pub const CELL_ATTRIBUTE: &str = "qip.cell";
/// The OTLP resource attribute carrying the whole entity id,
/// `service/region/cell`, the same string [`DeploymentKey::entity_key`] holds.
pub const DEPLOYMENT_ATTRIBUTE: &str = "qip.deployment";
/// The synthetic series an ingestion check queries: one gauge per signal
/// class, valued at the number of this process's series in that class.
pub const CLASS_SERIES: &str = "qip_entity_signal_series";
/// The data-point attribute on [`CLASS_SERIES`] naming the class.
pub const CLASS_ATTRIBUTE: &str = "qip.signal_class";
/// What a series no class claims is counted under, so it is visible rather
/// than silently attached to whichever class is nearest.
pub const UNCLASSIFIED: &str = "unclassified";

/// Which of the five classes a metric belongs to, or `None` when no prefix
/// claims it. The first matching row wins, and the order is the argument:
/// `qip_edge_orders_*` is trading behaviour although it begins `qip_edge_`,
/// so it is listed before the infrastructure rows that would otherwise claim
/// the rest of the edge plane.
pub fn signal_class_of(metric: &str) -> Option<SignalClass> {
    use SignalClass::{Application, DataQuality, Infrastructure, ModelHealth, TradingBehaviour};
    const TABLE: &[(&str, SignalClass)] = &[
        ("qip_data_", DataQuality),
        ("qip_ingestion_", DataQuality),
        ("qip_sense_bridge_", DataQuality),
        ("qip_universe_", DataQuality),
        ("qip_belief_", ModelHealth),
        ("qip_model_", ModelHealth),
        ("qip_hypothes", ModelHealth),
        ("qip_counterfactual", ModelHealth),
        ("qip_agent_", ModelHealth),
        ("qip_reason_", ModelHealth),
        ("qip_family_", ModelHealth),
        ("qip_rule_", ModelHealth),
        ("qip_theses_", ModelHealth),
        ("qip_orders_", TradingBehaviour),
        ("qip_risk_", TradingBehaviour),
        ("qip_portfolio_", TradingBehaviour),
        ("qip_execution_", TradingBehaviour),
        ("qip_hedge_", TradingBehaviour),
        ("qip_proposals_", TradingBehaviour),
        ("qip_simulation_", TradingBehaviour),
        ("qip_limit_", TradingBehaviour),
        ("qip_live_fills", TradingBehaviour),
        ("qip_kill_switch", TradingBehaviour),
        ("qip_venue_", TradingBehaviour),
        ("qip_feasibility_", TradingBehaviour),
        ("qip_central_orders_", TradingBehaviour),
        ("qip_central_fills_", TradingBehaviour),
        ("qip_edge_orders_", TradingBehaviour),
        ("qip_edge_refusals_", TradingBehaviour),
        ("qip_edge_signals_", TradingBehaviour),
        ("qip_edge_internal_", TradingBehaviour),
        ("qip_edge_netting_", TradingBehaviour),
        ("qip_edge_halted", TradingBehaviour),
        ("qip_edge_reconciliation_", TradingBehaviour),
        ("qip_event_fabric_", Infrastructure),
        ("qip_fabric_", Infrastructure),
        ("qip_edge_mesh_", Infrastructure),
        ("qip_edge_peer_", Infrastructure),
        ("qip_edge_clock_", Infrastructure),
        ("qip_edge_capability_", Infrastructure),
        ("qip_event_log_", Infrastructure),
        ("qip_journal_", Infrastructure),
        ("qip_events_", Infrastructure),
        ("qip_event_lag_", Infrastructure),
        ("qip_observability_export_", Infrastructure),
        ("qip_metrics_export_", Infrastructure),
        ("qip_service_saturation_", Infrastructure),
        ("qip_service_", Application),
        ("qip_cycle", Application),
        ("qip_stage_", Application),
        ("qip_edge_work_", Application),
        ("qip_telemetry_", Application),
    ];
    TABLE
        .iter()
        .find(|(prefix, _)| metric.starts_with(prefix))
        .map(|(_, class)| *class)
}

/// The three keys every binary stamps on what it exports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentKey {
    service: String,
    region: String,
    cell: String,
}

impl DeploymentKey {
    /// Refuses a blank part, and a part holding `/` because `a/b` + `c` and
    /// `a` + `b/c` would collide in the joined id. A key built from an empty
    /// region would put every region's signals on one node and read as one
    /// healthy deployment.
    pub fn new(service: &str, region: &str, cell: &str) -> Result<Self> {
        for (name, value) in [("service", service), ("region", region), ("cell", cell)] {
            if value.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "deployment {name} is blank; set it in the configuration"
                )));
            }
            if value.contains('/') {
                return Err(Error::invalid(format!(
                    "deployment {name} {value:?} contains '/', which separates the key's parts"
                )));
            }
        }
        Ok(Self {
            service: service.to_string(),
            region: region.to_string(),
            cell: cell.to_string(),
        })
    }

    pub fn service(&self) -> &str {
        &self.service
    }

    pub fn region(&self) -> &str {
        &self.region
    }

    pub fn cell(&self) -> &str {
        &self.cell
    }

    /// `service/region/cell`.
    pub fn id(&self) -> String {
        format!("{}/{}/{}", self.service, self.region, self.cell)
    }

    /// The per-binary node, the same key `qip-deepbrain` builds.
    pub fn entity_key(&self) -> EntityKey {
        EntityKey::new("deployment", self.id())
    }

    /// Every entity a signal from this binary concerns. `region` and `cell`
    /// are shared by every binary deployed there, which is what makes two
    /// binaries' signals meet on one node.
    pub fn entities(&self) -> Vec<EntityKey> {
        vec![
            self.entity_key(),
            EntityKey::new("service", self.service.as_str()),
            EntityKey::new("region", self.region.as_str()),
            EntityKey::new("cell", self.cell.as_str()),
        ]
    }
}

impl Snapshot {
    /// Series per signal class, in class order. A class no series falls in is
    /// present with zero: the ingestion check must be able to tell "this
    /// binary has nothing in that class" from "this binary did not report".
    pub fn class_census(&self) -> BTreeMap<&'static str, u64> {
        let mut census: BTreeMap<&'static str, u64> = [
            SignalClass::Infrastructure,
            SignalClass::Application,
            SignalClass::DataQuality,
            SignalClass::ModelHealth,
            SignalClass::TradingBehaviour,
        ]
        .into_iter()
        .map(|class| (class_name(class), 0))
        .collect();
        census.insert(UNCLASSIFIED, 0);
        for series in &self.series {
            let name = signal_class_of(&series.name).map_or(UNCLASSIFIED, class_name);
            *census.entry(name).or_insert(0) += 1;
        }
        census
    }

    /// [`Snapshot::to_otlp_metrics`] with `key` on the resource and
    /// [`CLASS_SERIES`] appended, so a collector can join this process's
    /// signals to every other binary's on `region` and `cell`.
    pub fn to_otlp_metrics_keyed(
        &self,
        now_unix_nanos: i64,
        key: &DeploymentKey,
    ) -> serde_json::Value {
        let mut body = self.to_otlp_metrics(now_unix_nanos);
        let now = now_unix_nanos.to_string();
        let points: Vec<serde_json::Value> = self
            .class_census()
            .into_iter()
            .map(|(class, count)| {
                serde_json::json!({
                    "attributes": [{"key": CLASS_ATTRIBUTE, "value": {"stringValue": class}}],
                    "timeUnixNano": now,
                    "asDouble": count as f64,
                })
            })
            .collect();
        let resource = &mut body["resourceMetrics"][0];
        if let Some(attributes) = resource["resource"]["attributes"].as_array_mut() {
            for (name, value) in [
                (REGION_ATTRIBUTE, key.region()),
                (CELL_ATTRIBUTE, key.cell()),
                (DEPLOYMENT_ATTRIBUTE, &key.id()),
            ] {
                attributes.push(serde_json::json!({"key": name, "value": {"stringValue": value}}));
            }
        }
        if let Some(metrics) = resource["scopeMetrics"][0]["metrics"].as_array_mut() {
            metrics.push(serde_json::json!({
                "name": CLASS_SERIES,
                "description": "Series this process holds in each signal class (ADR 0156 5.6)",
                "unit": "",
                "gauge": {"dataPoints": points},
            }));
        }
        body
    }
}

fn class_name(class: SignalClass) -> &'static str {
    match class {
        SignalClass::Infrastructure => "infrastructure",
        SignalClass::Application => "application",
        SignalClass::DataQuality => "data_quality",
        SignalClass::ModelHealth => "model_health",
        SignalClass::TradingBehaviour => "trading_behaviour",
    }
}
