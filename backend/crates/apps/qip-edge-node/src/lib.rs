//! The edge cell node's composable parts.
//!
//! `main.rs` is the process: it reads the environment, refuses to start
//! without what a cell needs, and serves the health surface. This library is
//! what that process is assembled *from*, exposed so the pieces can be tested
//! against the same types the binary uses rather than against a copy of them.
//!
//! Every module is a seam: the venue seam, where the cell's orders meet a
//! matching engine; the *selection* of that venue, which is the one decision
//! in this binary whose wrong answer is not recoverable; the feed and the
//! pass, where the venue's depth reaches the cell and the cell's decision
//! reaches the venue; the durability seam, where the cell's decision record
//! leaves the process; and the mesh seam, where the cell's state reaches the
//! central plane and the central plane's signed capital reaches the cell.
//! Each is somewhere the node
//! could look healthy while doing nothing — or, in the venue's case, while
//! doing something nobody asked for — so each is exercised against the types
//! the binary actually uses.

/// The ceiling on the capital the whole cell may commit, as the deployment
/// states it; the centre's share funds the cell up to it.
pub mod allocation;
/// The arbitrage desk, built from the payload's whitelist once capital arrives.
pub mod arbitrage;
pub mod control;
/// The §31.1 mirror: which venues are abroad, and this region's discipline.
pub mod cross_region;
/// The polled region-availability wire: which peers have gone dark (§36.3).
pub mod dark;
/// What this cell offers its peers: the touch of each book it holds, as
/// plain data for `qip_peer_link::boundary::ReflexPort` (ADR 0116).
pub mod edge_quotes;
pub mod event_fabric;
/// The simulated venue's quote feed, and the one value it may be configured as.
pub mod fabric_discovery;
pub mod feed;
pub mod gateway;
/// The second halt wire: a flag on the node's own filesystem, polled.
pub mod halt;
/// The health and scrape surface, on a thread of its own.
pub mod health;
/// The edge node's opt-in listing register (ADR 0220 decision 3).
pub mod listing_register;
pub mod market_state;
/// A measured borrow rate laid over the stated one (ADR 0681).
pub mod measured_borrow;
pub mod mesh;
pub mod mirror;
/// The outbox's configuration: spool, budgets, cadence, fabric endpoint.
pub mod outbox;
/// One pass of the node: feed, decide, act, reconcile.
pub mod pass;
/// Each venue's own message limits, as the deployment states them.
pub mod quote_limits;
/// The node's one reader of the peer link's rebalancing tasks.
pub mod rebalance_kept;
pub mod replay;
/// Cancel-and-replace of a stale resting order, beneath the cell's placer
/// seam — the caller `qip_routing::reprice` was written for.
pub mod reprice;
/// The cell's deterministic Risk Gate: the limits it evaluates, and the one
/// way this node obtains them.
pub mod risk;
/// The operator's rollback request: return to the previous policy payload
/// without a fetch (REFLEX-8071).
pub mod rollback;
pub mod scheduler;
/// The cell's share of its region's grant, as the health body reports it.
pub mod share;
/// The warm standby and the fencing lease that keeps it from being a second
/// owner of the venue session.
pub mod standby;
/// The strategies the payload's plan names, deployed under their grants.
pub mod strategies;
pub mod tape;
/// The node's own metric seam: the mesh link, rendered as a series.
pub mod telemetry;
pub mod trust;
pub mod venue;
/// The durable tick-lake replay path for `replay <lake-dir>` (R12-TICK-9006).
#[rustfmt::skip]
pub mod lake_replay;

use allocation::RegionCapital;
use cross_region::CrossRegionMirror;
use qip_core::Clock;
use qip_core::error::Result;
use qip_core::{Duration, ObjectId};
use qip_edge::cell::{Cell, CellConfig};
use qip_feature_dag::definition::ValueKind;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::features::standard_suite;
use qip_feature_dag::state::MarketState;
use qip_observability::Telemetry;
use qip_observability::metrics::Metrics;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::ir::Type;
use risk::CellRiskLimits;
use std::sync::Arc;
use telemetry::MeshSeries;

/// The cell configuration this node runs, from what its own configuration
/// names: the cell and region, the venues, and the venues' stated quote
/// limits, with every wire the node arms (R12-RES-8026).
///
/// Here rather than in `main.rs` so the configuration a test drives is the
/// one the binary assembles, not a replica of it. A replica let a change
/// that dropped the spool heartbeat bound from the binary pass every test
/// that checked the bound. `main.rs::cell_configuration` adds only what
/// comes from the process environment, the build identity, and prints the
/// digest.
pub fn cell_configuration(
    cell_id: &str,
    region: &str,
    venues: &[qip_contracts::venue::VenueId],
    quote_limits: &quote_limits::VenueQuoteLimits,
) -> Result<CellConfig> {
    let mut cell_config = CellConfig::new(cell_id, region);
    for venue in venues {
        cell_config = cell_config.with_venue(venue.clone());
    }
    // EXEC-004. Until this line every node ran one default budget on every
    // venue, so a venue's own rate and ratio were found out when the venue
    // enforced them. Stated limits refuse before the gateway is called; a
    // venue with none keeps the fallback ceiling, and that is said by name
    // rather than left to be assumed.
    let cell_config = quote_limits.apply(cell_config);
    // W0.9 and ADR 0100 §6: the journal drops what the relay has taken, so
    // memory holds what has not shipped rather than everything since start,
    // and the cell reads the journal-pressure wire the decision loop feeds
    // every turn. A wired cell nobody feeds stays halted, which is why the
    // wire is armed here and nowhere a spool is not.
    let cell_config = cell_config
        .with_journal_trimmed_on_ship()
        // The heartbeat bound the gauge judges the spool by, so the
        // envelope's ledger row states the same bound (R12-RES-8026).
        .with_journal_heartbeat(event_fabric::pressure::HEARTBEAT_BOUND)?
        // The pass reconciles the drop copy every pass (`pass.rs`,
        // `decide_act_reconcile`), so the envelope states its row.
        .with_drop_copy_reconciliation()
        // R12-RISK-5044 (owner decision 12): a stated edge must clear four
        // charged terms before an order exists: the fixed cost fraction, the
        // slippage of the sending price against the reference, square-root
        // impact from the instrument's `TransactionCostModel`, and this 25 bp
        // margin. Armed here because an unarmed gate is one nobody runs.
        // What this node does NOT do: no instrument costs are configured
        // (`with_instrument_costs` has no caller here, because no record
        // states a daily volume), and no committed strategy states an edge,
        // so the slippage and impact terms fire only in tests and a node
        // entry is refused as edgeless before any term is charged.
        .with_net_edge_margin_bp(qip_edge::cell::NET_EDGE_MARGIN_BP)?
        // ADR 0693: a directional signal that states no edge is refused, so
        // the gate above judges every entry rather than waving through the
        // ones nobody priced. Restrictive; no committed strategy declares an
        // edge yet, so until one does this node enters nothing.
        .with_edgeless_signals_refused();
    // ADR 0242, R12-RES-7099: the cell keeps the custody watch, fed by the
    // statement the simulated venue makes each pass.
    pass::arm_custody_watch(cell_config)
}

/// The spool-pressure gauge this node runs, with its two publishers: judged
/// against [`event_fabric::pressure::HEARTBEAT_BOUND`], the same bound
/// [`cell_configuration`] hands the cell for its ledger row. One function
/// for each, beside each other, so the gauge's bound and the envelope's
/// cannot be set in two places: until 2026-11-29 only `main.rs` handed the
/// bound to the gauge, a call no test could read (R12-RES-8026).
pub fn spool_gauge(
    thresholds: event_fabric::pressure::Thresholds,
    clock: Arc<dyn Clock>,
) -> Result<(
    event_fabric::pressure::PressureGauge,
    event_fabric::pressure::SpoolPublisher,
    event_fabric::pressure::DrainPublisher,
)> {
    event_fabric::pressure::PressureGauge::new(
        thresholds,
        clock,
        event_fabric::pressure::HEARTBEAT_BOUND,
    )
}

/// Everything in this node that records a metric, and the one registry all
/// of it records into.
///
/// Built by [`assemble`] rather than piecewise in `main.rs`, so that the
/// property `main.rs` cannot test — that the cell, the mesh series and the
/// scrape surface share a registry — is held by a function a test can call.
/// The registry the scrape serves is [`Self::scrape_registry`], and it is the
/// telemetry's own; the cell and the series were handed that same `Arc`, and
/// a test proves it by pointer identity rather than by reading the source.
#[derive(Debug)]
pub struct NodeAssembly {
    /// The process's telemetry. Only the metric half has a consumer at the
    /// edge; the tracer and the logger reach nothing in this node, and that
    /// is named rather than hidden behind a narrower constructor.
    pub telemetry: Telemetry,
    pub cell: Cell,
    pub mesh_series: MeshSeries,
}

impl NodeAssembly {
    /// The registry a scrape reads. Returned from the telemetry, not from a
    /// handle taken elsewhere, so that a second registry introduced anywhere
    /// in [`assemble`] shows up as a pointer that no longer matches.
    pub fn scrape_registry(&self) -> &Arc<Metrics> {
        &self.telemetry.metrics
    }
}

/// Wire the cell and the mesh series into the one registry the scrape serves,
/// under the one bound on what the whole cell may commit.
///
/// The defect this exists to make testable is one nothing at runtime would
/// report: a second `Metrics` built for the health thread. The cell would
/// record diligently into one registry while every scrape answered empty from
/// another, forever — the exact gap the edge's observability seam closes,
/// rebuilt one level up. `qip-fastbrain` and `qip-deepbrain` take their
/// registry handle the same way, before the telemetry is used anywhere else.
///
/// The region ceiling is a parameter rather than a later builder call for
/// the same reason: `Cell::with_region_allocation` existed, was tested, and
/// no composition root called it, so every node this binary built ran with
/// no bound on the sum of its strategies. Taking a [`RegionCapital`] here —
/// a type only [`RegionCapital::read`] can produce — means a node cannot be
/// assembled without an amount the deployment stated and this crate checked.
///
/// The mirror is here for the third instance of the same failure. §31.1's
/// `MirrorArrangement`, `Cell::install_mirror` and `CellConfig::venue_regions`
/// were built and proven, and every caller of all three was a test — so no
/// deployed cell ever held a venue in another region, and §30.2's mirrored
/// rows could not be reached by a running process. `None` is the state every
/// node has run in and stays legitimate: a cell all of whose venues are at
/// home. `Some` can only come from `CrossRegionMirror::read`, which has
/// already refused a venue this cell may not trade and a region with no
/// measured round trip, so the two halves are applied here rather than
/// re-argued.
///
/// The table opens **unfunded** under that amount (ADR 0039, option (a)):
/// the cell places nothing until a verified policy payload's grant manifest
/// names grants it holds, and the operator's amount is the most any share
/// will ever fund it to. Opened funded, as every node was before, two nodes
/// under one region's grant held two operator-typed amounts nothing summed,
/// and could together spend the grant twice before the centre's first
/// payload reached either — the double-spend window traceability F6 called
/// operator discipline. Opened unfunded, a node that has never been granted
/// to has nothing in advance, which is ADR 0008 read strictly; its health
/// body says so, and the cost — a fresh node sends nothing until the centre
/// ships it a share — is the ADR's stated price.
pub fn assemble(
    config: CellConfig,
    features: FeatureEngine,
    clock: Arc<dyn Clock>,
    allocation: RegionCapital,
    mirror: Option<CrossRegionMirror>,
) -> Result<NodeAssembly> {
    assemble_with_risk(
        config,
        features,
        clock,
        allocation,
        mirror,
        &CellRiskLimits::shipped(),
    )
}

/// [`assemble`], under the Risk Gate limits the deployment named.
///
/// The fifth instance of the pattern [`assemble`]'s documentation lists:
/// `Cell::with_risk_gate` existed, was tested, and no composition root called
/// it, so every order a deployed cell sent skipped the deterministic gate
/// (R12-RISK-4093, R12-RISK-7205). The limits are a parameter, and
/// [`assemble`] passes the shipped set rather than nothing, so there is no
/// path through this crate that builds a cell without a gate. The gate
/// measures its ratios against the region allocation: the most the
/// deployment says the whole cell may commit, and the only capital figure
/// the cell holds before the centre has granted it anything.
pub fn assemble_with_risk(
    mut config: CellConfig,
    features: FeatureEngine,
    clock: Arc<dyn Clock>,
    allocation: RegionCapital,
    mirror: Option<CrossRegionMirror>,
    risk: &CellRiskLimits,
) -> Result<NodeAssembly> {
    let risk_gate = risk.gate(allocation.amount())?;
    let cell_id = config.cell_id.clone();
    let region = config.region.clone();
    // Both halves of §31.1 go in here, for the third time the same reason
    // applies: `Cell::install_mirror` and `CellConfig::venue_regions` existed,
    // were tested, and no composition root wrote either, so every node this
    // binary built placed all of its venues at home and could compose no
    // mirror edge at all. Applied together and in this function, because a
    // node holding one half is worse than a node holding neither — venues
    // abroad with no arrangement refuses every cross-region cycle, and an
    // arrangement with no venue abroad is a band nothing looks up. A test can
    // call this; `main.rs` is a binary no test can call.
    if let Some(mirror) = &mirror {
        config.venue_regions = mirror.venue_regions().clone();
    }
    // The fourth instance. `qip_routing::health` could quarantine a venue
    // that rejects orders, was tested, and no cell held one: a venue that
    // was down failed every pass it was sent to, and with it every other
    // venue's orders in that pass. Armed here with the routing crate's own
    // defaults, so a deployed cell stops sending to a venue rejecting a
    // fifth of at least ten orders and tries it again five minutes later.
    config = config.with_venue_health(qip_routing::health::HealthPolicy::default());
    // R12-CAPITAL-4088: a deployed cell refuses every order against an
    // envelope without liquidity and leverage bounds. The centre's issuer
    // signs both into every grant, so on this path an unbounded envelope is
    // one the centre did not issue, and reading its silence as "unbounded"
    // is how a disconnected cell builds the position the bounds exist for.
    config = config.with_exposure_bounds_required();
    // R12-REFLEX-5038: a sale beyond what the cell holds long needs the
    // venue's stated borrow and funding. The simulated feed states neither,
    // because the simulated exchange models no lending, so on this path such
    // a sale is refused rather than sent on silence.
    config = config.with_borrow_required();
    // ADR 0126 decision 2: likewise a drawdown stop. The issuer signs one at
    // the loss limit into every grant, so an envelope without it is one the
    // centre did not issue.
    config = config.with_drawdown_stop_required();
    // EXEC-020: the node enables only the two modes its paper path actually
    // performs, order taking and routing, and only at the venues the cell may
    // trade. The other six modes (quoting, liquidity provision, derivatives,
    // event contracts, decentralised venues, physical marketplaces) stay
    // refused at `Cell::send` until someone records legal and operational
    // support for them. "Paper" is the recorded jurisdiction because the
    // simulated venues are the only ones a node can reach (ADR 0003).
    let mut mode_gate = qip_execution_engine::modes::ModeGate::new();
    let paper = qip_execution_engine::modes::ModeSupport {
        jurisdiction: "paper".to_string(),
        legally_permitted: true,
        operationally_supported: true,
    };
    for venue in &config.venues {
        for mode in [
            qip_execution_engine::modes::ExecutionMode::OrderTaking,
            qip_execution_engine::modes::ExecutionMode::Routing,
        ] {
            mode_gate.enable(venue.as_str(), mode, &paper)?;
        }
    }
    let telemetry = Telemetry::foreground("qip-edge-node", clock);
    let metrics: Arc<Metrics> = Arc::clone(&telemetry.metrics);
    let mut cell = Cell::new(config, features)?
        .with_mode_gate(mode_gate)
        .with_risk_gate(risk_gate)
        .with_metrics(Arc::clone(&metrics))
        .with_unfunded_region(allocation.amount())?;
    if let Some(mirror) = mirror {
        cell.install_mirror(mirror.into_arrangement())?;
    }
    let mesh_series = MeshSeries::new(metrics, &cell_id, &region);
    Ok(NodeAssembly {
        telemetry,
        cell,
        mesh_series,
    })
}

/// The standard feature suite for one instrument, registered into a fresh
/// [`FeatureEngine`], and the [`FeatureCatalogue`] naming exactly the
/// features that registration put there.
///
/// Before this, the engine and the catalogue were built independently by
/// nobody in agreement: `main.rs` constructed
/// `FeatureEngine::new(MarketState::default(), ..)` and registered nothing,
/// and `strategies::StrategyInstaller` compiled every plan against
/// `FeatureCatalogue::new()`. Two empty vocabularies never disagree, which is
/// why no test caught it — every fixture plan used a literal condition
/// (`Expr::Flag(true)`) rather than a computed feature. A plan naming
/// `microprice` was refused at compile with "not registered in the feature
/// graph" regardless of how the engine was built, and had the compiler
/// somehow accepted it, the engine still had nothing to compute the value
/// from. This function is the one place both are built, from the one call to
/// [`standard_suite`], so the catalogue a strategy compiles against cannot
/// name a feature the paired engine does not also carry.
///
/// Takes a subject rather than assuming one: [`standard_suite`] is defined
/// per instrument, and this crate's binary does not yet know at start-up
/// which instruments a cell will trade — a caller compiling a strategy
/// already holds that instrument in the specification it is compiling, and a
/// caller assembling a cell holds it in configuration or in the first plan
/// applied. Neither is decided here.
pub fn standard_engine_and_catalogue(
    subject: &ObjectId,
    max_staleness: Duration,
) -> Result<(FeatureEngine, FeatureCatalogue)> {
    let mut engine = FeatureEngine::new(MarketState::default(), max_staleness);
    let mut catalogue = FeatureCatalogue::new();
    for definition in standard_suite(subject) {
        let key = definition.key();
        let value_type = match definition.value_kind() {
            ValueKind::Exact => Type::Exact,
            ValueKind::Statistic => Type::Statistic,
            ValueKind::Count => Type::Count,
            ValueKind::Flag => Type::Flag,
        };
        catalogue.declare(key, value_type)?;
        engine.register(definition)?;
    }
    Ok((engine, catalogue))
}
