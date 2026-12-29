//! The edge cell node.
//!
//! One region's hot execution path, running next to the venues it trades. It
//! decides without asking the central plane — that is what a cell is for — so
//! everything that bounds it has to be present locally before it starts:
//!
//! * A **capital envelope key**. Without it the cell cannot verify a grant,
//!   and a cell that cannot verify capital must not trade. Refusing to start
//!   is the correct behaviour; starting and trading on unverified grants is
//!   not.
//! * A **cell identity**. An envelope is scoped to one cell, and a node that
//!   does not know which cell it is cannot check that scope.
//! * A **venue set**. What this cell may reach, independent of what any
//!   envelope permits; an order clears both or neither.
//! * A **region allocation**. The one amount the whole cell may commit,
//!   across every strategy it runs. Each envelope bounds one strategy and
//!   nothing on any wire bounds their sum, so a cell without this can spend
//!   every envelope in full while partitioned from the centre — see
//!   `qip_edge_node::allocation` for why it is refused rather than defaulted.
//!
//! And one thing it must be *told*, because the default is the safe answer and
//! silence has to keep selecting it: **which venue adapter the orders go
//! through**. Absent any configuration the cell places against the in-process
//! matching engine and nothing leaves this process, which is what every
//! deployment of this binary has done until now. Naming the REST order-entry
//! adapter opens a socket to a real venue, and `qip_edge_node::venue` refuses
//! that unless an operator has written the destination out — because nothing
//! in this platform's code can tell a venue's sandbox host from its production
//! host, and the start-up banner says so beside the address it will use.
//!
//! What it keeps, and what it deliberately does not, is settled here too. The
//! journal — every decision and every refusal — is shipped to the configured
//! store, because a cell that dies is a cell whose record is the only account
//! of what it did. Its books, features and stream watermarks are *not*, and
//! that is not an omission: a cell rebuilds its books from the feed, and a
//! book restored from disk is a position nobody has reconciled against the
//! venue. Restoring it would make the cell trade against a picture of the
//! market that stopped being true when the process died.
//!
//! The node cannot reach a language model, and the guarantee is structural
//! rather than checked here: `qip-edge` and this binary do not depend on
//! `qip-ai` directly or transitively, and a workspace architecture test keeps
//! it that way. There is no runtime check because there is nothing to check —
//! the call does not exist to be made.

use qip_arbitrage::SearchSettings;
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueId;
use qip_core::deployment::{COMPUTE_ENGINE_PRODUCT_FILE, Deployment, DeploymentMarkers};
use qip_core::error::{Error, Result};
use qip_core::secret::FILE_SUFFIX;
use qip_core::{Clock, Decimal, Duration, ManualClock, SystemClock, Timestamp};
use qip_edge::cell::{CellConfig, Placer, PricingPolicy};
use qip_edge::fencing::Fence;
use qip_edge::settlement::SettlementTerms;
use qip_edge::telemetry::CellMetrics;
use qip_edge_node::allocation::RegionCapital;
use qip_edge_node::arbitrage::{
    ArbitrageInstaller, MAX_LEGS_VARIABLE, STRATEGY_VARIABLE, parse_max_legs,
};
use qip_edge_node::control::{
    CustodyPoller, CustodySilenceFlag, Handoff as ControlHandoff, PlanCompiler, Poller,
};
use qip_edge_node::cross_region::{CrossRegionMirror, MIRROR_VARIABLE, no_declaration_line};
use qip_edge_node::dark::DarkRegionWire;
use qip_edge_node::event_fabric::drain::{Drain, DrainConfig, LakeSink, Sink, deployed_lake_sink};
use qip_edge_node::event_fabric::inputs::RecordedInputs;
use qip_edge_node::event_fabric::mirror::FabricMirror;
use qip_edge_node::event_fabric::placement::{
    Placement, WRITER_CPU_VARIABLE, current_placement, parse_writer_cpu, pin_current_thread,
};
use qip_edge_node::event_fabric::pressure::Thresholds;
use qip_edge_node::event_fabric::relay::{JournalRelay, RelayConfig};
use qip_edge_node::event_fabric::telemetry::OutboxTelemetry;
use qip_edge_node::event_fabric::writer::{self, SpoolWriter, WriterConfig};
use qip_edge_node::feed::{FEED_VARIABLE, FeedChoice, SIMULATED_FEED, SimulatedFeed};
use qip_edge_node::gateway::{NodeGateway, SETTLEMENT_VARIABLE, parse_settlement};
use qip_edge_node::halt::{FLAG_VARIABLE, HaltFlag};
use qip_edge_node::health::{self, HealthSnapshot};
use qip_edge_node::listing_register::{LISTING_REGISTER_VARIABLE, ListingRegister};
use qip_edge_node::mesh::MeshWorker;
use qip_edge_node::mesh::{MeshLink, MeshSettings, PEER_VARIABLE};
use qip_edge_node::mirror::StoreMirror;
use qip_edge_node::outbox::{
    FABRIC_URL_VARIABLE, FabricSettings, PASS_INTERVAL, SPOOL_BUDGET_BYTES, journal_bound,
    read_fabric, spool_dir, spool_survives_the_machine,
};
use qip_edge_node::pass::PassMeter;
use qip_edge_node::quote_limits::{QUOTE_LIMITS_VARIABLE, VenueQuoteLimits};
use qip_edge_node::reprice::{REPRICE_VARIABLE, Requoter, parse_reprice};
use qip_edge_node::risk::{CellRiskLimits, RISK_LIMITS_VARIABLE};
use qip_edge_node::rollback::{ROLLBACK_VARIABLE, RollbackRequest, RollbackWire};
use qip_edge_node::scheduler::{DecisionLoop, HealthFacts, InstantClock, MarkerFacts, Outbox};
use qip_edge_node::share::RegionShareStatus;
use qip_edge_node::standby::{
    FileLeaseStore, LEASE_VARIABLE, LeaseKeeper, LeaseThread, LeaseTiming, NAME_VARIABLE,
    ROLE_VARIABLE, SimulatedSessions, StandbySettings,
};
use qip_edge_node::strategies::{
    MARKETABLE, PLAN_VARIABLE, PRICING_VARIABLE, REST_AT_MID_PREFIX, StrategyInstaller,
    parse_pricing,
};
use qip_edge_node::tape::{TAPE_VARIABLE, seed_venue_from_path};
use qip_edge_node::telemetry::PeerSeries;
use qip_edge_node::trust::{TRUST_BUNDLE_VARIABLE, choose_root};
use qip_edge_node::venue::{ACKNOWLEDGEMENT_VARIABLE, ADAPTER_VARIABLE, VenueChoice};
use qip_edge_node::{NodeAssembly, assemble_with_risk};
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_observability::metrics::Metrics;
use qip_peer_link::{CLOCK_BOUND_VARIABLE, LISTEN_VARIABLE, PEERS_VARIABLE, PeerMesh};
use qip_routing::reprice::RepricePolicy;
use qip_storage::lake::LAKE_NAMESPACE;
use qip_storage::segment::log::{SegmentLog, SegmentLogConfig};
use qip_storage::settings::{ROOT_VARIABLE, StorageSettings, TARGET_VARIABLE};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The file holding this build's own identity (ADR 0155 section 14), written
/// by the unit that starts the process.
const BUILD_IDENTITY_VARIABLE: &str = "QIP_BUILD_IDENTITY_FILE";

/// The shared envelope key a node without a trust bundle verifies grants
/// under. Its `_FILE` form is built from this name and [`FILE_SUFFIX`], so the
/// source holds one literal the committed name list can be checked against.
const ENVELOPE_KEY_VARIABLE: &str = "QIP_CAPITAL_ENVELOPE_KEY";

/// Exit code for a configuration problem, matching `sysexits.h`.
///
/// Distinct from a general failure so an orchestrator can tell "this node was
/// deployed wrong" from "this node broke", and stop restarting the first.
const EX_CONFIG: i32 = 78;
/// The exit status `replay` ends with when the recorded session did not
/// reproduce; distinct from a configuration refusal so a script can tell a
/// divergence from a misconfigured replay.
const EX_DIVERGED: i32 = 2;

/// Where `replay` reads control frames from: a directory holding the fabric's
/// indexed archive of the control stream.
const REPLAY_CONTROL_ARCHIVE_VARIABLE: &str = "QIP_REPLAY_CONTROL_ARCHIVE";

/// How long one health request may take to arrive, and its answer to be
/// written, before the node gives up on it.
///
/// The health surface has its own thread now (`qip_edge_node::health`), so a
/// client holding a socket open no longer stops the cell deciding; it still
/// stops every later probe on that single-threaded server, which reads as a
/// dead node to the orchestrator. Two seconds is far longer than a loopback
/// probe or the Ops Agent's scrape needs, and far shorter than either one's
/// own timeout.
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// The spool's segment size. Small enough that the drain's seal cadence,
/// not the size trigger, decides when a quiet cell's records retire.
const SPOOL_ROLL_BYTES: u64 = 1 << 20;

/// Handoffs the decision thread may have in flight to the relay, and the
/// relay to the writer. A full channel is a refused flush, never a wait.
const HANDOFF_CAPACITY: usize = 1_024;

/// How long the writer and relay wait on an empty channel before beating
/// or checking for a stop.
const WRITER_POLL: std::time::Duration = std::time::Duration::from_millis(50);

/// The most handoffs the writer groups into one fsync.
const WRITER_GROUP: usize = 256;

/// Compiled plans waiting for a pass boundary.
const PLAN_HANDOFF_CAPACITY: usize = 16;

/// How often the halt flag and region wire are read, and how long a reading
/// is believed — past it, the wire reads as engaged (§46.2).
const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(250);
const POLL_BOUND: std::time::Duration = std::time::Duration::from_secs(2);

/// Mesh polls waiting for a pass boundary.
const MESH_CAPACITY: usize = 16;

fn main() {
    // `qip-edge-node replay <spool-dir>` re-drives a recorded session instead
    // of running the node (ADR 0100 §8, SLICE-39); every other invocation runs
    // the node as before. A subcommand rather than a variable, because a node
    // that could be switched into replay by its environment is a node whose
    // deployment could stop trading without anyone changing its binary's
    // arguments.
    let arguments: Vec<String> = std::env::args().collect();
    let outcome = match arguments.get(1).map(String::as_str) {
        Some("replay") => replay_command(&arguments[2..]),
        // `qip-edge-node replay-manifests --spool <dir> --cell-digest <hex>`,
        // read before any configuration: it reads a spool and serves nothing,
        // so it must not need the variables a node does.
        Some("replay-manifests") => match qip_edge_node::replay::run(&arguments[2..]) {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                return;
            }
            Err(error) => {
                eprintln!("qip-edge-node: {}", error.message());
                std::process::exit(EX_CONFIG);
            }
        },
        _ => run(),
    };
    match outcome {
        Ok(()) => {}
        Err(error) if error.message().starts_with("configuration:") => {
            eprintln!("qip-edge-node: {}", error.message());
            std::process::exit(EX_CONFIG);
        }
        Err(error) => {
            eprintln!("qip-edge-node: {}", error.message());
            std::process::exit(1);
        }
    }
}

/// Everything the node needs before it may start.
#[derive(Debug)]
struct NodeConfig {
    cell_id: String,
    region: String,
    venues: Vec<VenueId>,
    /// ADR 0110 decision 5 and ADR 0112: which deployment this node is in,
    /// named and never inferred. Decides whether the shared key may still
    /// stand after its removal date and whether the fabric link may be
    /// plaintext — `local` only, for both.
    deployment: Deployment,
    /// The committed trust bundle, when the node verifies under ADR 0110.
    trust_bundle: Option<String>,
    /// The shared HMAC key, for the release that keeps it. Never both this
    /// and `trust_bundle`; `qip_edge_node::trust::choose_root` refuses the
    /// pair.
    shared_key: Option<Vec<u8>>,
    /// The capital the whole cell may commit. Required, and a `RegionCapital`
    /// rather than a `Decimal` so the only value that can reach the cell is
    /// one that passed `RegionCapital::read` — see `qip_edge_node::allocation`.
    region_allocation: RegionCapital,
    health_port: u16,
    storage: StorageSettings,
    /// Where the central plane is, when there is one. `None` is a cell running
    /// detached, which ADR 0008 makes a legitimate state rather than a
    /// misconfiguration — see `qip_edge_node::mesh`.
    mesh: Option<MeshSettings>,
    /// The second halt wire, when the deployment has mounted one. `None` is
    /// a node with the broadcast halt alone, which is named in the list of
    /// production requirements rather than silently accepted — see
    /// `qip_edge_node::halt`.
    halt_flag: Option<HaltFlag>,
    /// The custody-silence flag beside the halt flag (R12-RES-7099).
    custody_silence: Option<CustodySilenceFlag>,
    /// §36.3's region wire, beside the halt flag and under no variable of its
    /// own — see `qip_edge_node::dark` for why the same mount carries both.
    /// `None` is a node with no halt flag either, which can never be told
    /// that a peer region has gone dark.
    region_wire: Option<DarkRegionWire>,
    /// The operator's rollback request (REFLEX-8071), when the deployment
    /// names one. `None` is a node whose resident previous payload can be
    /// returned to by nobody — see `qip_edge_node::rollback`.
    rollback: Option<RollbackRequest>,
    /// The strategy whose grant funds the arbitrage desk, when this node
    /// runs one. `None` installs no desk and is named in the production
    /// requirements — see `qip_edge_node::arbitrage`.
    arbitrage_strategy: Option<StrategyId>,
    /// What the desk searches under, the maximum leg count in force above
    /// all (MESH-010). The engine's defaults when `QIP_ARBITRAGE_MAX_LEGS`
    /// is unset; a value outside two to twenty stops the process — see
    /// `qip_edge_node::arbitrage::parse_max_legs`.
    arbitrage_search: SearchSettings,
    /// The feed the pass loop prices from. `None` is a node that runs no
    /// pass at all — announced, never defaulted — and the only `Some` is the
    /// simulator; see `qip_edge_node::feed` for why a live feed is refused
    /// at start rather than read.
    feed: Option<FeedChoice>,
    /// How every strategy the plan deploys is priced at the venue, until
    /// the plan slot carries a policy of its own. `None` deploys nothing
    /// and is named in the production requirements; a value that is not
    /// one of the two forms stops the process — see
    /// `qip_edge_node::strategies`.
    pricing: Option<PricingPolicy>,
    /// Where the compiled plan the payload names by digest is read from.
    /// `None` deploys nothing and is named in the production requirements.
    plan_path: Option<PathBuf>,
    /// When a resting order is stale enough to withdraw and re-send at the
    /// touch. `None` leaves every resting order where it was sent until its
    /// time to live and is named in the production requirements; a value
    /// with no feed to run passes is refused, because a policy nothing
    /// consults is a control that reads as one — see
    /// `qip_edge_node::reprice`.
    reprice: Option<RepricePolicy>,
    /// When the simulated venue settles what it fills (ADR 0530). Instant
    /// unless a cycle is stated; a cycle with no feed to run passes is
    /// refused, because no pass would ever fill or settle under it — see
    /// `qip_edge_node::gateway::parse_settlement`.
    settlement: SettlementTerms,
    /// Which of this node's venues are abroad and under what discipline this
    /// region mirrors each instrument (§31.1). `None` is a cell all of whose
    /// venues are at home — every node deployed so far — and is announced at
    /// start-up rather than assumed; see `qip_edge_node::cross_region`.
    mirror: Option<CrossRegionMirror>,
    /// Each venue's own message rate and message-to-trade ratio (EXEC-004).
    /// Empty is every venue on the cell's fallback ceiling, announced venue
    /// by venue at start-up; an entry that is malformed, or names a venue
    /// outside `QIP_VENUES`, stops the process — see
    /// `qip_edge_node::quote_limits`.
    quote_limits: VenueQuoteLimits,
    /// The fabric partition the spool drains to, when one is configured —
    /// see `qip_edge_node::outbox`. Taken once, because it holds the token.
    fabric: Option<FabricSettings>,
    /// The limits the cell's deterministic Risk Gate evaluates. Never
    /// absent: unset is the shipped set, and a named file that cannot be
    /// read or names a limit the cell cannot evaluate stops the process —
    /// see `qip_edge_node::risk`.
    risk_limits: CellRiskLimits,
    /// The fencing lease this process holds or stands by for, when it runs
    /// as one of a primary/standby pair. `None` is a node with no standby,
    /// announced — see `qip_edge_node::standby`.
    standby: Option<StandbySettings>,
    /// The peer Reflex Mesh, when this cell has peers. `None` is a cell that
    /// coordinates with no other cell directly, announced — see
    /// `qip_peer_link`.
    peers: Option<PeerMesh>,
    /// The core the spool writer is pinned to, when the deployment names
    /// one — see `qip_edge_node::event_fabric::placement`.
    writer_cpu: Option<usize>,
    /// The committed tape that seeds the simulated venue (R12-MESH-1166,
    /// decision 33.101). `None` is a node with no market source.
    venue_tape: Option<PathBuf>,
    /// The listing register the tape's instruments are admitted under
    /// (ADR 0220 decision 3, decision 33.111). `None` is the fail-closed
    /// gateway that lists nothing; required whenever `venue_tape` is set.
    listing_register: Option<PathBuf>,
}

impl NodeConfig {
    /// Read the environment, naming every missing value at once.
    ///
    /// Reporting the first missing variable and exiting makes deploying a new
    /// cell a sequence of restarts. Reporting all of them makes it one.
    fn from_env() -> Result<Self> {
        Self::read(&|name| std::env::var(name).ok())
    }

    /// The same, against any lookup: the composition root's reader, made pure
    /// so a test boots it from a map without mutating the process environment
    /// (which the 2024 edition makes unsafe).
    fn read(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Self> {
        let mut missing = Vec::new();
        let cell_id = required("QIP_CELL_ID", &mut missing, lookup);
        let region = required("QIP_CELL_REGION", &mut missing, lookup);
        // The shared key is optional now: a node verifying under the trust
        // bundle must not hold it, and `choose_root` refuses a node with
        // neither. Read here, through the `_FILE` indirection, so the refusal
        // names the variable rather than a path.
        let shared_key = qip_core::secret::resolve_from(
            ENVELOPE_KEY_VARIABLE,
            lookup(ENVELOPE_KEY_VARIABLE),
            lookup(&format!("{ENVELOPE_KEY_VARIABLE}{FILE_SUFFIX}")),
        )
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?
        .filter(|value| !value.trim().is_empty())
        .map(String::into_bytes);
        let trust_bundle = lookup(TRUST_BUNDLE_VARIABLE).filter(|value| !value.trim().is_empty());
        let deployment_name = required("QIP_DEPLOYMENT", &mut missing, lookup);
        let venues = required("QIP_VENUES", &mut missing, lookup);
        // Spelled as a literal beside the other four rather than through
        // `allocation::ALLOCATION_VARIABLE`: the acceptance walk in
        // `manifest_wiring.rs` learns what this binary refuses to start
        // without by reading the quoted name in each `required` call, and a
        // name it could not see there is a crash loop it could not warn a
        // deployment about. (That walk reads comments too, so this one must
        // not spell the call with a placeholder name inside the quotes.)
        let region_allocation = required("QIP_REGION_ALLOCATION", &mut missing, lookup);

        if !missing.is_empty() {
            return Err(Error::invalid(format!(
                "configuration: {} must be set",
                missing.join(", ")
            )));
        }

        // Checked before anything below opens a port or a store, and refused
        // outright: a node whose allocation is unparseable or zero must never
        // reach the cell with a number it made up in place of one.
        let region_allocation = RegionCapital::read(Some(&region_allocation))?;
        // `local` is refused on a Compute Engine guest (the DMI product
        // name) or under Cloud Run or Kubernetes: `add-metadata` setting
        // local+plaintext must not re-admit the seed key and a plaintext
        // fabric link on a deployed node.
        let deployment = Deployment::parse_observed(
            Some(&deployment_name),
            &DeploymentMarkers::observe(
                lookup,
                std::fs::read_to_string(COMPUTE_ENGINE_PRODUCT_FILE)
                    .ok()
                    .as_deref(),
            ),
        )
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;

        let venues: Vec<VenueId> = venues
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(VenueId::new)
            .collect();
        if venues.is_empty() {
            return Err(Error::invalid(
                "configuration: QIP_VENUES names no venue; a cell with no venue has nothing to do",
            ));
        }

        let health_port = match lookup("QIP_HEALTH_PORT") {
            Some(value) => value.parse::<u16>().map_err(|_| {
                Error::invalid(format!(
                    "configuration: QIP_HEALTH_PORT is not a port: {value}"
                ))
            })?,
            None => 8080,
        };

        // `QIP_MIRROR_PATH` used to select the journal's destination on its
        // own, beside the variables every other binary reads. Ignoring it now
        // would leave a cell that was deployed with it writing its journal
        // nowhere while its configuration still claimed a path, so it is
        // refused with the replacement named rather than quietly dropped.
        if lookup("QIP_MIRROR_PATH").is_some_and(|value| !value.trim().is_empty()) {
            return Err(Error::invalid(format!(
                "configuration: QIP_MIRROR_PATH is no longer read. The journal goes to the \
                 store named by {TARGET_VARIABLE} and {ROOT_VARIABLE}, the same two variables \
                 every other binary reads; set {TARGET_VARIABLE}=engine and {ROOT_VARIABLE} to \
                 the path you had here"
            )));
        }

        let storage = StorageSettings::from_env(&|name| lookup(name))
            .and_then(StorageSettings::require_authoritative)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
        let mesh = MeshSettings::read(lookup, &cell_id, &region)?;
        // Set but unusable is refused; unset is a node without the second
        // wire, which is allowed and announced.
        let halt_flag = match lookup(FLAG_VARIABLE) {
            Some(value) if !value.trim().is_empty() => Some(HaltFlag::at(value.trim())?),
            _ => None,
        };
        // Derived from the flag rather than read on its own: one mount, one
        // operator's hand, and therefore no second variable a deployment can
        // set inconsistently with the first.
        let region_wire = halt_flag
            .as_ref()
            .and_then(|flag| DarkRegionWire::beside(flag.path()));
        let custody_silence = halt_flag
            .as_ref()
            .and_then(|flag| CustodySilenceFlag::beside(flag.path()));
        // Set but unusable is refused, as the halt flag is; unset is a node
        // with no rollback control, which is how every node ran before it.
        let rollback = match lookup(ROLLBACK_VARIABLE) {
            Some(value) if !value.trim().is_empty() => Some(RollbackRequest::at(value.trim())?),
            Some(value) if !value.is_empty() => {
                return Err(Error::invalid(format!(
                    "configuration: {ROLLBACK_VARIABLE} is whitespace; name an absolute path, \
                     or unset it to run with no rollback control"
                )));
            }
            _ => None,
        };

        let arbitrage_strategy = match lookup(STRATEGY_VARIABLE) {
            Some(value) if !value.trim().is_empty() => Some(StrategyId::new(value.trim())),
            _ => None,
        };
        let max_legs = lookup(MAX_LEGS_VARIABLE);
        let arbitrage_search = parse_max_legs(max_legs.as_deref())?;
        if max_legs.is_some_and(|value| !value.trim().is_empty()) && arbitrage_strategy.is_none() {
            return Err(Error::invalid(format!(
                "configuration: {MAX_LEGS_VARIABLE} is set and {STRATEGY_VARIABLE} is not; a \
                 node with no desk scans no cycle, and a leg limit nothing consults reads as a \
                 control. Set {STRATEGY_VARIABLE} or unset {MAX_LEGS_VARIABLE}"
            )));
        }
        let feed = FeedChoice::read(lookup(FEED_VARIABLE).as_deref())?;
        let pricing = parse_pricing(lookup(PRICING_VARIABLE).as_deref())?;
        let plan_path = match lookup(PLAN_VARIABLE) {
            Some(value) if !value.trim().is_empty() => Some(PathBuf::from(value.trim())),
            _ => None,
        };
        // R12-MESH-1166: the production market source and the listing register
        // it needs (ADR 0220 decision 3). Unset is a node with no market source
        // and the fail-closed gateway that admits no listing; named but
        // unreadable is refused at start, never lowered to an empty source.
        let venue_tape = match lookup(TAPE_VARIABLE) {
            Some(value) if !value.trim().is_empty() => Some(PathBuf::from(value.trim())),
            Some(value) if !value.is_empty() => {
                return Err(Error::invalid(format!(
                    "configuration: {TAPE_VARIABLE} is whitespace; name the committed tape file \
                     path, or unset it to run with no market source"
                )));
            }
            _ => None,
        };
        let listing_register = match lookup(LISTING_REGISTER_VARIABLE) {
            Some(value) if !value.trim().is_empty() => Some(PathBuf::from(value.trim())),
            Some(value) if !value.is_empty() => {
                return Err(Error::invalid(format!(
                    "configuration: {LISTING_REGISTER_VARIABLE} is whitespace; name the listing \
                     register file, or unset it to keep the fail-closed gateway"
                )));
            }
            _ => None,
        };
        if venue_tape.is_some() && listing_register.is_none() {
            return Err(Error::invalid(format!(
                "configuration: {TAPE_VARIABLE} names a market source and \
                 {LISTING_REGISTER_VARIABLE} is unset; seeding the simulated venue needs the \
                 register that admits the tape's instruments (ADR 0220 decision 3)"
            )));
        }
        let reprice = parse_reprice(lookup(REPRICE_VARIABLE).as_deref())?;
        let settlement = parse_settlement(lookup(SETTLEMENT_VARIABLE).as_deref())?;
        if !settlement.is_instant() && feed.is_none() {
            return Err(Error::invalid(format!(
                "configuration: {SETTLEMENT_VARIABLE} states a settlement cycle and \
                 {FEED_VARIABLE} is not set; a node that runs no pass fills nothing and settles \
                 nothing, and a calendar nothing consults reads as a control. Set \
                 {FEED_VARIABLE}={SIMULATED_FEED} or unset {SETTLEMENT_VARIABLE}"
            )));
        }
        // Read against the venue list and the region above, because both
        // refusals it carries need them: a venue placed abroad that this cell
        // may not trade, and a region that is the cell's own. Read here rather
        // than after the store is opened, so a declaration nobody can satisfy
        // stops the process before anything is bound.
        let mirror = CrossRegionMirror::read(lookup(MIRROR_VARIABLE).as_deref(), &region, &venues)?;
        // Read against the venue list for the same reason the mirror is: a
        // limit stated for a venue this cell may not trade binds nothing.
        let quote_limits =
            VenueQuoteLimits::read(lookup(QUOTE_LIMITS_VARIABLE).as_deref(), &venues)?;
        if reprice.is_some() && feed.is_none() {
            return Err(Error::invalid(format!(
                "configuration: {REPRICE_VARIABLE} is set and {FEED_VARIABLE} is not; a node \
                 that runs no pass consults no requote policy, and a policy nothing consults \
                 reads as a control. Set {FEED_VARIABLE}={SIMULATED_FEED} or unset \
                 {REPRICE_VARIABLE}"
            )));
        }

        let fabric = read_fabric(lookup)?;
        let writer_cpu = parse_writer_cpu(lookup(WRITER_CPU_VARIABLE).as_deref())?;
        // ADR 0112: the peer mesh is mutual TLS with this node's workload
        // certificate, and plaintext only where the deployment is `local`
        // and says `plaintext` — and then on loopback alone. The certificate
        // is loaded only when a peer mesh is configured, so a cell with no
        // peers needs none; under `cas` it is issued in `run`, and the mesh
        // is refused here, before anything opens, if it is malformed
        // (`qip_peer_link::PeerMesh`, lane B108).
        let peers = PeerMesh::read(
            &cell_id,
            lookup(LISTEN_VARIABLE).as_deref(),
            lookup(PEERS_VARIABLE).as_deref(),
            lookup(CLOCK_BOUND_VARIABLE).as_deref(),
            deployment,
            lookup,
        )?;
        let standby = StandbySettings::read(
            lookup(LEASE_VARIABLE).as_deref(),
            lookup(ROLE_VARIABLE).as_deref(),
            lookup(NAME_VARIABLE).as_deref(),
            deployment,
        )?;
        let risk_limits = CellRiskLimits::read(lookup(RISK_LIMITS_VARIABLE).as_deref(), |path| {
            std::fs::read_to_string(path)
        })?;

        Ok(Self {
            cell_id,
            region,
            venues,
            deployment,
            trust_bundle,
            shared_key,
            region_allocation,
            health_port,
            storage,
            mesh,
            halt_flag,
            custody_silence,
            region_wire,
            rollback,
            arbitrage_strategy,
            arbitrage_search,
            feed,
            pricing,
            plan_path,
            reprice,
            settlement,
            mirror,
            quote_limits,
            fabric,
            risk_limits,
            standby,
            peers,
            writer_cpu,
            venue_tape,
            listing_register,
        })
    }
}

fn required(
    name: &str,
    missing: &mut Vec<String>,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> String {
    match lookup(name) {
        Some(value) if !value.trim().is_empty() => value,
        _ => {
            missing.push(name.to_string());
            String::new()
        }
    }
}

/// A required credential, from its variable or from the file the deployment
/// mounted it at.
///
/// Separate from [`required`] because a credential has the second source and
/// ordinary configuration does not, and because the two failures are not the
/// same: a variable nobody set belongs in the collected `missing` list, while a
/// file that is named and unreadable is a specific fault whose message names
/// the path. Collapsing the second into "must be set" would send an operator
/// looking for a variable that is, in fact, already set.
/// The cell's configuration as this node runs it, with the digest every pass
/// marker carries (ADR 0100 §8). One function for the two callers that need
/// the same answer: `run`, which stamps the digest on every marker, and
/// `replay_command`, which must rebuild the cell under the same configuration
/// or be refused on the digest. Two copies of this block would be two
/// configurations that could silently drift apart, and a replay that
/// "reproduced" a session under a configuration nobody ran.
fn cell_configuration(config: &NodeConfig) -> Result<(CellConfig, String)> {
    // Everything but the build identity, in the library, so a test drives
    // this exact configuration (R12-RES-8026).
    let cell_config = qip_edge_node::cell_configuration(
        &config.cell_id,
        &config.region,
        &config.venues,
        &config.quote_limits,
    )?;
    // ADR 0155 section 14: the identity of this build, from a file the unit
    // that starts the process writes, never from the network, in line with
    // "secrets and facts reach the process as files". Unset leaves the
    // deployment wire unbuilt; set and unreadable stops the process, because
    // a node that cannot say which build it is cannot be judged against the
    // set of builds the centre accepts.
    let cell_config = match std::env::var(BUILD_IDENTITY_VARIABLE) {
        Ok(path) if !path.trim().is_empty() => {
            let identity = std::fs::read_to_string(path.trim()).map_err(|error| {
                Error::io(format!(
                    "configuration: {BUILD_IDENTITY_VARIABLE} names {path}, which cannot be read: \
                     {error}; write the build identity there or unset the variable"
                ))
            })?;
            cell_config.with_build_identity(identity.trim())?
        }
        _ => cell_config,
    };
    // Recorded on every pass marker, so a replay can refuse to call a pass
    // reproduced under a configuration it was not run under.
    let config_digest = qip_core::sha256_hex(format!("{cell_config:?}").as_bytes());
    // Printed before widening: it is what `replay-manifests --cell-digest`
    // takes, and the replay widens it with the gateway settings it assumes.
    println!("qip-edge-node: cell configuration digest {config_digest}");
    Ok((cell_config, config_digest))
}

/// `qip-edge-node replay <spool-dir>`: rebuild this node's cell from the same
/// environment `run` reads, read the recorded session off `spool-dir`, and
/// re-drive every recorded pass against it (`qip_edge_node::replay`).
///
/// The spool is read through a copy (`replay::with_spool_copy`): opening a
/// `SegmentLog` recovers a torn tail, and on a running node's spool that tail
/// is the batch its writer is appending, so the node's own directory is never
/// the one opened. Control
/// frames come from the fabric's archive of the control stream when
/// `QIP_REPLAY_CONTROL_ARCHIVE` names its directory; with no archive a pass
/// that consumed a control frame is reported as diverged at that frame rather
/// than replayed without it. A node on a live gateway is refused: the slice
/// replays the seeded simulated venue and nothing else (ADR 0003, §8).
///
/// Exit status: zero when the session is reproduced, two when it diverged,
/// one on a refusal.
fn replay_command(arguments: &[String]) -> Result<()> {
    if arguments.first().map(String::as_str) == Some("--timing") {
        return replay_timing_command(arguments);
    }
    let target = arguments
        .first()
        .map(String::as_str)
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| {
            Error::invalid(
                "configuration: `replay` takes the spool directory or lake directory to replay as \
                 its one argument",
            )
        })?;
    if qip_edge_node::lake_replay::is_lake_directory(Path::new(target)) {
        return lake_replay_command(target);
    }
    let report = replay_once(Some(target))?;
    if !report.is_reproduced() {
        std::process::exit(EX_DIVERGED);
    }
    Ok(())
}

/// `qip-edge-node replay --timing <runs> <spool-dir>`: the timed spool mode
/// (R12-REFLEX-8066), unchanged.
///
/// Mutation: in `replay_command`/`replay_once`, build the cell from a
/// configuration other than `cell_configuration()` (or drop the pass markers
/// from the spool read) and the verdict stops being REPRODUCED.
fn replay_timing_command(arguments: &[String]) -> Result<()> {
    let runs = parse_timing_runs(arguments.get(1).map(String::as_str))?;
    let spool = arguments.get(2).map(String::as_str);
    // R12-REFLEX-8066: the same spool, `runs` times, each pass timed by the
    // monotonic clock outside the cell, reported with the host tuning this
    // boot carries. A host tuning is adopted only when one node replaying
    // one spool, booted with it and without it, shows the difference; the
    // figures are printed, never written to a file, because an absolute
    // timing committed from one machine is a number nobody else can check.
    let mut latencies = Vec::new();
    for _ in 0..runs {
        let report = replay_once(spool)?;
        if !report.is_reproduced() {
            eprintln!(
                "qip-edge-node: a timed replay diverged; its timings measure a different run \
                 and are not reported"
            );
            std::process::exit(EX_DIVERGED);
        }
        latencies.extend(report.pass_latencies);
    }
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let tuning = qip_edge_node::replay::host_tuning(&cmdline)
        .into_iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join(" ");
    match qip_edge_node::replay::LatencySummary::of(&latencies) {
        Some(summary) => println!(
            "qip-edge-node: timing over {runs} replays ({tuning}): {}",
            summary.describe()
        ),
        None => println!("qip-edge-node: timing over {runs} replays ({tuning}): no pass timed"),
    }
    Ok(())
}

/// `qip-edge-node replay <lake-dir>`: replay a durable filesystem lake a
/// prior `qip-edge-node` process sealed on the simulated feed, through
/// [`qip_edge_node::lake_replay`], on a fresh cell (R12-TICK-9006; owner
/// decision 13 of 2026-11-29).
///
/// It opens no venue feed: the only market view is [`ReplayFeed`] over the
/// ticks read from the lake. It still reads `NodeConfig` from the
/// environment, so `QIP_VENUE_FEED`'s refusal is unchanged (any value but
/// `simulated` is refused by the same reader), and it refuses a memory
/// storage configuration: a memory lake holds no retained history.
fn lake_replay_command(lake: &str) -> Result<()> {
    let config = NodeConfig::from_env()?;
    if config.storage.target() == qip_storage::StorageTarget::Memory {
        return Err(Error::invalid(format!(
            "configuration: {TARGET_VARIABLE} is memory, a memory lake holds no retained \
             history; `replay <lake-dir>` reads the filesystem lake a prior qip-edge-node process \
             sealed, so set {TARGET_VARIABLE}=engine or file"
        )));
    }
    let history = qip_edge_node::lake_replay::read_durable_lake(Path::new(lake))?;
    let first = history.first_instant().ok_or_else(|| {
        Error::invalid(format!(
            "the lake at {lake} holds no tick (empty lake); replay refuses an empty lake"
        ))
    })?;
    let _trust = choose_root(
        config.trust_bundle.as_deref(),
        config.shared_key.as_deref(),
        config.deployment,
        SystemClock.now(),
    )?;
    let (cell_config, _config_digest) = cell_configuration(&config)?;
    let clock = Arc::new(ManualClock::new(first));
    let NodeAssembly {
        telemetry,
        mut cell,
        ..
    } = assembled(&config, cell_config, Arc::clone(&clock) as Arc<dyn Clock>)?;
    let gateway_venue = config.venues.first().cloned().ok_or_else(|| {
        Error::invalid(
            "configuration: QIP_VENUES names no venue, so there is no venue to rebuild a \
             gateway for; set QIP_VENUES to a comma-separated venue list",
        )
    })?;
    let ceiling = cell.autonomy().ceiling();
    let choice = VenueChoice::from_env(&gateway_venue, ceiling.is_live())?;
    if matches!(choice, VenueChoice::Live(_)) {
        return Err(Error::denied(
            "lake replay re-drives passes against the seeded simulated venue only; a node on a \
             live gateway recorded no venue this binary can rebuild (ADR 0003)",
        ));
    }
    // Same venue construction as `run`: the listing register and committed
    // tape seed the fresh simulated gateway the original node ran against.
    let mut gateway = match open_venue(&config, &choice, gateway_venue.clone(), first)? {
        NodeGateway::Simulated(gateway) => gateway,
        NodeGateway::Live(_) => {
            return Err(Error::denied(
                "lake replay re-drives passes against the seeded simulated venue only; a node on \
                 a live gateway recorded no venue this binary can rebuild (ADR 0003)",
            ));
        }
    };
    // The settlement calendar the recorded node ran on, as `run` installs it
    // on the simulated venue before the first pass.
    gateway.install_settlement_terms(config.settlement.clone())?;
    // The requoter as `run` builds it; a replay without one would re-drive a
    // node that configured none and diverge on its first requote.
    let mut requoter = match &config.reprice {
        Some(policy) => Some(Requoter::new(
            policy.clone(),
            CellMetrics::new(
                Arc::clone(&telemetry.metrics),
                &config.cell_id,
                &config.region,
            ),
        )?),
        None => None,
    };
    let report = qip_edge_node::lake_replay::replay_history(
        &history,
        &mut cell,
        &mut gateway,
        requoter.as_mut(),
        clock.as_ref(),
    )?;
    println!(
        "qip-edge-node: replaying lake at {}: {} tick(s) across {} pass(es), {} segment(s)",
        history.root.display(),
        history.tick_count,
        history.pass_count(),
        history.segments
    );
    println!("qip-edge-node: {}", report.describe());
    Ok(())
}

/// How many times `replay --timing` replays the spool: a whole number from
/// one to [`MAX_TIMING_RUNS`], refused rather than clamped otherwise.
fn parse_timing_runs(value: Option<&str>) -> Result<u32> {
    value
        .and_then(|text| text.trim().parse::<u32>().ok())
        .filter(|runs| (1..=MAX_TIMING_RUNS).contains(runs))
        .ok_or_else(|| {
            Error::invalid(format!(
                "configuration: `replay --timing <runs> <spool-dir>` takes a whole number of \
                 runs from 1 to {MAX_TIMING_RUNS}"
            ))
        })
}

/// The most replays one timing run makes: enough for stable tails over a
/// short spool, few enough that a typo cannot hold a node for a day.
const MAX_TIMING_RUNS: u32 = 1_000;

fn replay_once(spool: Option<&str>) -> Result<qip_edge_node::replay::ReplayReport> {
    let spool = spool
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| {
            Error::invalid(
                "configuration: `replay` takes the spool directory to replay as its one argument",
            )
        })?;
    let config = NodeConfig::from_env()?;
    let trust = choose_root(
        config.trust_bundle.as_deref(),
        config.shared_key.as_deref(),
        config.deployment,
        SystemClock.now(),
    )?;
    let (cell_config, config_digest) = cell_configuration(&config)?;
    let gateway_venue = config.venues.first().cloned().ok_or_else(|| {
        Error::invalid(
            "configuration: QIP_VENUES names no venue, so there is no venue to rebuild a \
             gateway for; set QIP_VENUES to a comma-separated venue list",
        )
    })?;

    // The session first, so a spool that holds nothing is refused before a
    // cell is assembled.
    let clock = Arc::new(qip_core::ManualClock::new(qip_core::Timestamp::from_secs(
        0,
    )));
    let session =
        qip_edge_node::replay::RecordedSession::from_spool_directory(std::path::Path::new(spool))
            .map_err(|error| {
            Error::invalid(format!(
                "configuration: the spool at {spool} cannot be read: {}",
                error.message()
            ))
        })?;
    let first = session.first_instant().ok_or_else(|| {
        Error::invalid("the spool holds no pass marker; there is no recorded pass to replay")
    })?;
    clock.set(first);
    println!(
        "qip-edge-node: replaying {}/{}: {} recorded passes",
        session.cell(),
        session.session(),
        session.passes().len()
    );

    let NodeAssembly {
        telemetry,
        mut cell,
        ..
    } = assembled(&config, cell_config, Arc::clone(&clock) as Arc<dyn Clock>)?;
    // `run` seats the chain epoch on the spool writer's session before the
    // first turn, and every `ChainOpened` entry carries it; a rebuilt cell
    // without it would diverge on the first order sent.
    let epoch: u64 = session.session().parse().map_err(|error| {
        Error::invalid(format!(
            "the recorded session '{}' is not a chain epoch this binary can seat: {error}",
            session.session()
        ))
    })?;
    cell.set_chain_epoch(epoch)?;
    let ceiling = cell.autonomy().ceiling();
    let choice = VenueChoice::from_env(&gateway_venue, ceiling.is_live())?;
    let VenueChoice::Simulated { seed } = &choice else {
        return Err(Error::denied(
            "replay re-drives passes against the seeded simulated venue only; a node on a live \
             gateway recorded no venue this binary can rebuild (ADR 0003; ADR 0100 §8)",
        ));
    };
    let config_digest = qip_edge_node::gateway::widen_config_digest(
        &config_digest,
        &qip_edge_node::gateway::SimulatedGateway::default_settings(),
    );
    let mut gateway =
        qip_edge_node::gateway::SimulatedGateway::new(gateway_venue.clone(), *seed, first)?;
    // The calendar the recorded node ran on, so a replayed fill settles on
    // the pass it settled on (ADR 0530).
    gateway.install_settlement_terms(config.settlement.clone())?;
    let feed = SimulatedFeed::new(gateway_venue);
    feed.attach_settling(&mut cell, gateway.settlement_terms())?;
    let strategies = StrategyInstaller::new(config.plan_path.clone(), config.pricing);
    // The requoter as `run` builds it, over the assembly's registry: a replay
    // without one would re-drive a node that configured none, and diverge on
    // its first requote.
    let requoter = match &config.reprice {
        Some(policy) => Some(Requoter::new(
            policy.clone(),
            CellMetrics::new(
                Arc::clone(&telemetry.metrics),
                &config.cell_id,
                &config.region,
            ),
        )?),
        None => None,
    };
    let rebuilt = qip_edge_node::replay::Rebuilt {
        cell,
        gateway,
        feed,
        requoter,
        strategies: Some(strategies),
        config_digest,
        gateway_seed: *seed,
    };

    let archive = std::env::var(REPLAY_CONTROL_ARCHIVE_VARIABLE)
        .ok()
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty());
    let control: Box<dyn qip_edge_node::replay::ControlSource> = match archive {
        Some(path) => {
            let store = qip_storage::blob::FileBlobStore::open(&path).map_err(|error| {
                Error::invalid(format!(
                    "configuration: {REPLAY_CONTROL_ARCHIVE_VARIABLE} names {path}, which cannot \
                     be opened as a blob store: {}",
                    error.message()
                ))
            })?;
            println!("qip-edge-node: control frames from the archive at {path}");
            Box::new(qip_edge_node::replay::ArchivedControl::new(
                qip_storage::segment::archive::ArchiveReader::new(Arc::new(store)),
            ))
        }
        None => {
            println!(
                "qip-edge-node: {REPLAY_CONTROL_ARCHIVE_VARIABLE} unset: a pass that consumed a \
                 control frame is reported as diverged at that frame"
            );
            Box::new(qip_edge_node::replay::FixtureControl::new())
        }
    };
    let report = qip_edge_node::replay::replay(
        &session,
        rebuilt,
        control.as_ref(),
        &qip_edge_node::replay::ReplayTrust {
            trust,
            grant_memory: qip_edge::mesh::DEFAULT_GRANT_MEMORY,
        },
        &clock,
    )?;
    println!("qip-edge-node: {}", report.describe());
    Ok(report)
}

/// The one assembly the binary takes its cell and registry from, with the
/// risk limits the configuration read. `run` and `replay_command` both come
/// through here, so the rebuilt cell is assembled by the same call as the
/// recorded one and `telemetry_wiring.rs`'s guard — that `main.rs` assembles
/// once and builds no registry of its own — keeps counting one call.
///
/// The feature engine is built empty, and not left that way: which
/// instruments this cell will trade is the plan's to say, so
/// `StrategyInstaller` registers the standard suite for each strategy's
/// subject as it deploys it (`Cell::register_features`). An engine nothing
/// registered into was what every node ran until then.
fn assembled(
    config: &NodeConfig,
    cell_config: CellConfig,
    clock: Arc<dyn Clock>,
) -> Result<NodeAssembly> {
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    assemble_with_risk(
        cell_config,
        features,
        clock,
        config.region_allocation,
        config.mirror.clone(),
        &config.risk_limits,
    )
}

/// Open the gateway the venue choice names and, before anything is served,
/// hand it the listing register and let the committed market source seed
/// the simulated venue (R12-MESH-1166, ADR 0220 decision 3). One function
/// for `run` and its test, so a mutation dropping either wire fails the
/// test that asserts the node offers a quote.
fn open_venue(
    config: &NodeConfig,
    choice: &VenueChoice,
    venue: VenueId,
    started: Timestamp,
) -> Result<NodeGateway> {
    let mut gateway = NodeGateway::open(choice, venue, started)?;
    if let Some(path) = &config.listing_register {
        let register = ListingRegister::read_file(path)?;
        let simulated = gateway.simulated_mut().ok_or_else(|| {
            Error::invalid(format!(
                "configuration: {LISTING_REGISTER_VARIABLE} names a simulated-venue listing \
                 register and this node's venue adapter is not the simulator; the register \
                 admits nothing on a live gateway"
            ))
        })?;
        register.apply(simulated)?;
        println!(
            "qip-edge-node: listing register {}: {} permission(s) in jurisdiction {}",
            path.display(),
            register.rows(),
            register.jurisdiction()
        );
    }
    if let Some(path) = &config.venue_tape {
        let simulated = gateway.simulated_for_feed()?;
        let seeded = seed_venue_from_path(simulated, path, config.feed, started)?;
        if seeded.applied == 0 {
            return Err(Error::invalid(format!(
                "configuration: {TAPE_VARIABLE} names {} and no line is receivable by {}; \
                 the simulated venue would rest no book",
                path.display(),
                started.to_rfc3339()
            )));
        }
        println!(
            "qip-edge-node: venue tape {} applied {} event(s), receivable {}..={}; the \
             simulated venue now rests the book the committed tape states",
            path.display(),
            seeded.applied,
            seeded
                .first_receive
                .map(|at| at.to_rfc3339())
                .unwrap_or_else(|| "none".to_string()),
            seeded
                .last_receive
                .map(|at| at.to_rfc3339())
                .unwrap_or_else(|| "none".to_string())
        );
    }
    Ok(gateway)
}

fn run() -> Result<()> {
    let mut config = NodeConfig::from_env()?;

    // The clock is read once, here, at the boundary. Everything inside the
    // cell takes a timestamp as a parameter, which is what makes a session
    // replayable from its journal.
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let started = clock.now();

    // What every grant, payload and halt is verified against (ADR 0110):
    // the trust bundle's public keys, or the shared key for its last
    // release. Chosen before anything is bound, and refused when there is
    // neither — a cell that cannot verify a grant must not trade.
    let trust = choose_root(
        config.trust_bundle.as_deref(),
        config.shared_key.as_deref(),
        config.deployment,
        started,
    )?;
    println!("qip-edge-node: trust root {}", trust.describe());

    let (cell_config, config_digest) = cell_configuration(&config)?;
    for line in config.quote_limits.banner_lines() {
        println!("{line}");
    }
    for venue in config.quote_limits.unstated(&config.venues) {
        println!(
            "qip-edge-node: awaiting {QUOTE_LIMITS_VARIABLE} for {venue}: without it this venue \
             runs the cell's default message ceiling, which is no venue's stated limit, and \
             its message-to-trade ratio narrows quoting without refusing it"
        );
    }
    // The cell, the mesh series and the registry the scrape serves are wired
    // together in the library, where a test can prove they are one registry.
    // Assembled piecewise here, that property was held by a source check on
    // this file, which a second `Telemetry` inserted between the lines passed.
    // The region allocation goes in by the same door, for the same reason:
    // the builder that installs it was called by no composition root for as
    // long as calling it was optional.
    let NodeAssembly {
        telemetry,
        mut cell,
        mesh_series,
    } = assembled(&config, cell_config, Arc::clone(&clock))?;
    // Said at start, because which limits the reflex path refuses on is the
    // first thing an operator reading a refusal under `risk_gate` needs.
    println!("qip-edge-node: {}", config.risk_limits.describe());
    // Said before the venue banner, because which venues are abroad changes
    // what the venue line below means: two venues in one region compose a
    // transport edge and two across a boundary compose a mirror edge, and an
    // operator reading only the venue list cannot tell which this node builds.
    match &config.mirror {
        Some(mirror) => println!("{}", mirror.banner_line()),
        None => println!("{}", no_declaration_line(&config.region)),
    }
    let metrics: &Arc<Metrics> = &telemetry.metrics;

    // The venue seam, and the one decision in this binary that is not
    // recoverable if it is wrong. Read before anything is opened and announced
    // before anything is sent: the banner is printed first so that an operator
    // watching a node fail to start still learns where it was about to send
    // orders.
    //
    // The ceiling is read from the cell's own autonomy controller rather than
    // from configuration, so "this deployment permits live execution" is
    // decided by the thing that would permit it.
    //
    // `from_env` already refuses an empty venue list, so this arm is not
    // expected to run; it is a refusal rather than an `expect` because a
    // composition root refuses invalid configuration by name and never
    // panics on it (`.claude/rules/architecture/00-boundaries.md`). A panic
    // here would be the one exit from this binary that named no variable to
    // set, and it was the one `expect` outside tests in the workspace.
    let gateway_venue = config.venues.first().cloned().ok_or_else(|| {
        Error::invalid(
            "configuration: QIP_VENUES names no venue, so there is no venue to open a \
             gateway to; set QIP_VENUES to a comma-separated venue list",
        )
    })?;
    let ceiling = cell.autonomy().ceiling();
    let choice = VenueChoice::from_env(&gateway_venue, ceiling.is_live())?;
    for line in choice.banner_lines(ceiling.as_str()) {
        println!("{line}");
    }
    // Widened here, where the gateway choice is known: a replay under other
    // gateway settings must refuse on the digest, not reproduce under a fill
    // model nobody can name (ADR 0155 section 16).
    let config_digest = match &choice {
        VenueChoice::Simulated { .. } => qip_edge_node::gateway::widen_config_digest(
            &config_digest,
            &qip_edge_node::gateway::SimulatedGateway::default_settings(),
        ),
        VenueChoice::Live(_) => config_digest,
    };
    let mut gateway = open_venue(&config, &choice, gateway_venue.clone(), started)?;

    // The fencing lease, before the feed and before anything is served: a
    // standby that reported healthy before its fence was installed would be
    // a second owner for as long as that took. Refused on any adapter but
    // the simulator, because the venue-session check a promotion requires
    // exists only for the simulator, whose session is its process.
    let lease_thread = match &config.standby {
        Some(settings) => {
            if !matches!(choice, VenueChoice::Simulated { .. }) {
                return Err(Error::invalid(format!(
                    "configuration: {LEASE_VARIABLE} is set on a node whose venue adapter is not                      the simulator; a standby promotes only once every venue reports the old                      holder's session ended, and no adapter but the simulator can answer that                      yet"
                )));
            }
            let fence = Fence::new();
            cell.install_fence(fence.clone());
            let store = FileLeaseStore::at(&settings.path)?;
            let keeper = LeaseKeeper::new(
                &settings.name,
                settings.role,
                LeaseTiming::deployed()?,
                Arc::new(store),
                fence,
                config.venues.clone(),
                Box::new(SimulatedSessions),
            )?;
            println!(
                "qip-edge-node: fencing lease at {} as {} `{}`: ttl {:?}, margin {:?}; this cell                  places nothing until it holds the epoch. The file store is correct on one host                  only: a standby in another zone needs a store with a conditional write, which                  this tree does not have",
                settings.path.display(),
                settings.role.as_str(),
                settings.name,
                keeper.timing().ttl,
                keeper.timing().margin,
            );
            Some(LeaseThread::spawn(keeper, Arc::clone(&clock))?)
        }
        None => None,
    };

    // The feed, bound to the cell before anything is served. Refused here,
    // and not at the first pass, if the gateway it would price is not the
    // simulator: a simulated feed on a live gateway would send real orders
    // priced off a book nobody trades, and the node must not come up to
    // find that out.
    let feed = match config.feed {
        Some(FeedChoice::Simulated) => {
            let simulated = gateway.simulated_for_feed()?;
            // One statement of the venue's calendar, read by the venue's
            // settlement clock and by the cell's settlement gate (ADR 0530).
            simulated.install_settlement_terms(config.settlement.clone())?;
            let feed = SimulatedFeed::new(gateway_venue);
            feed.attach_settling(&mut cell, simulated.settlement_terms())?;
            Some(feed)
        }
        None => None,
    };
    // The requoter, recording into the registry the scrape serves — the
    // same handle the cell was given, so its one series sits beside the
    // cell's. `from_env` has already refused a policy with no feed.
    let requoter = match &config.reprice {
        Some(policy) => {
            let requoter = Requoter::new(
                policy.clone(),
                CellMetrics::new(Arc::clone(metrics), &config.cell_id, &config.region),
            )?;
            println!(
                "qip-edge-node: requote policy tick={} stale at {} tick(s) or {} bps, \
                 {} requotes per order, {} per instrument per {:.0}s",
                policy.tick,
                policy.max_drift_ticks,
                policy.max_drift_bps_f64,
                policy.max_requotes_per_order,
                policy.max_requotes_per_instrument,
                policy.per_instrument_window.as_secs_f64()
            );
            Some(requoter)
        }
        None => None,
    };

    // The store is opened and proven writable before the health surface binds.
    // A node that started, reported healthy, and only discovered at the first
    // flush that its journal had nowhere to go would have been trading for
    // however long that took with no record anybody could read afterwards.
    config
        .storage
        .preflight()
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let mirror = StoreMirror::open(
        config.storage.key_value("cell-journal")?,
        &config.cell_id,
        started,
    )?;
    let retained_sessions = mirror.retained_sessions()?;
    // §36.3's node-crash row: "that region dark; reconciles against every
    // venue before resuming". A store that already holds a session is a
    // previous run of this cell, and this process knows nothing about the
    // orders that run left resting — it rebuilds its books from the feed and
    // chains its journal onto genesis. So the cell forms no order until every
    // venue's own account has agreed with its record.
    //
    // Armed here rather than inside the cell, and only on the evidence of a
    // prior session: a cell that armed itself on every start would stop the
    // genuinely first start of every node for ever, waiting for an account of
    // a venue it has never sent anything to, which is a gate that cannot open
    // rather than a control that fires.
    if retained_sessions > 0 {
        cell.require_reconciliation_before_resuming(
            format!(
                "this journal store already holds {retained_sessions} session(s), so this \
                 process is a restart of a cell that has run before"
            ),
            started,
        )?;
        println!(
            "qip-edge-node: reconciling before resuming: {} venue(s) must answer with what they \
             hold open for this cell before it forms an order (§36.3)",
            config.venues.len()
        );
    }

    // The table is printed as the cell holds it, not as configuration read
    // it, so the banner is a claim about the cell and not about a variable —
    // the two were allowed to differ for as long as no root installed the
    // value it read. Both numbers, because they are different facts: the
    // ceiling is the operator's and the bound is the centre's share, which
    // is nothing until a payload names one (ADR 0039).
    let share = RegionShareStatus::of(&cell);
    println!(
        "qip-edge-node cell={} region={} venues={} region_ceiling={} region_bound={} \
         live_capable={} gateway={}({}) adapter={} reaches_a_socket={}",
        config.cell_id,
        config.region,
        config.venues.len(),
        share
            .ceiling
            .map_or_else(|| "none".to_string(), |ceiling| ceiling.to_string()),
        share
            .bound
            .map_or_else(|| "none".to_string(), |bound| bound.to_string()),
        ceiling.is_live(),
        gateway.class(),
        gateway.venue(),
        choice.selector(),
        gateway.reaches_a_socket()
    );
    if let Some(why) = &share.why {
        println!("qip-edge-node: region share: {why}");
    }

    for line in config.storage.banner_lines(
        &["the cell's decision journal, chained within each session"],
        &[
            "the order books and every feature derived from them",
            "the feed watermarks",
            "the halt state",
        ],
    ) {
        println!("{line}");
    }
    println!("  prior sessions:   {retained_sessions} retained in this store");
    if !config.storage.is_durable() {
        // Not fatal: the cell still records locally and still refuses what it
        // should. Saying so is what keeps it from looking healthy — an
        // operator reading this line knows the record dies with the process.
        eprintln!(
            "qip-edge-node: the journal is held in memory only and will not survive this \
             process; set {TARGET_VARIABLE}=engine and {ROOT_VARIABLE} to keep it"
        );
    }

    // The mesh link, when a peer is configured. Built after the store is proven
    // writable and before the health surface binds, so a node that cannot even
    // parse its peer address fails as a configuration error rather than as a
    // process that reported healthy and then never spoke to the centre.
    let link = match &config.mesh {
        Some(settings) => {
            let link = MeshLink::connect(settings, trust.clone(), Arc::clone(&clock))?;
            println!("qip-edge-node: mesh peer {}", link.peer());
            Some(link)
        }
        None => None,
    };

    // The desk's installer, when the node is told which strategy funds it.
    // It holds nothing until a grant arrives over the mesh and installs
    // nothing until a whitelist does, so a node with no peer can never grow
    // a desk — which is right, since neither input can reach it.
    let installer = config.arbitrage_strategy.clone().map(|strategy| {
        ArbitrageInstaller::new(strategy, config.venues.clone())
            .with_search(config.arbitrage_search)
            .in_region(&config.region)
    });
    // The plan's installer, always: it holds the grants for strategies the
    // plan will name and deploys them once a fresh, verified payload names
    // a plan whose bytes are at the configured path. With no pricing or no
    // path it deploys nothing and says which on every tick, so a node
    // running no strategy is a node whose log says why.
    let strategies = StrategyInstaller::new(config.plan_path.clone(), config.pricing);

    for requirement in missing_production_requirements(
        config.mesh.is_some(),
        config.halt_flag.is_some(),
        installer.is_some(),
        config.feed,
        &gateway,
        &strategies,
        requoter.is_some(),
        lease_thread.is_some(),
    ) {
        println!("qip-edge-node: awaiting {requirement}");
    }
    // The maximum leg count in force, said out loud when there is a desk to
    // hold it to: a limit an operator has to infer from the absence of long
    // cycles is a limit nobody can check against what they configured.
    if let Some(installer) = &installer {
        println!(
            "qip-edge-node: arbitrage cycles of at most {} legs ({MAX_LEGS_VARIABLE}); a longer \
             one is refused under arbitrage_scan_length",
            installer.max_legs()
        );
    }
    if let Some(flag) = &config.halt_flag {
        println!(
            "qip-edge-node: polled halt flag at {}",
            flag.path().display()
        );
    }
    // §36.3's region wire, beside the halt flag and under no variable of its
    // own — see `qip_edge_node::dark` for why the same mount carries both.
    // Announced in both directions: a node with no wire can never be told
    // that a peer has gone dark, and an operator reading a cell that kept
    // mirroring through another region's outage needs to know that is the
    // reason rather than a gate that failed.
    match &config.region_wire {
        Some(wire) => println!(
            "qip-edge-node: region availability wire at {} (absent file: no region dark)",
            wire.path().display()
        ),
        None => println!(
            "qip-edge-node: no region availability wire ({FLAG_VARIABLE} unset): no peer region \
             can be declared dark on this node, so a cross-region mirror is gated only by \
             §31.1's reference window"
        ),
    }

    // ---- the outbox: spool, writer, relay, drain (ADR 0100 §1, §6) --------
    //
    // Built after the store is proven writable and before anything is
    // served, for the reason the store is: a node that reported healthy and
    // then found its spool unopenable would be deciding with no record.
    let outbox_telemetry = Arc::new(OutboxTelemetry::new(Arc::clone(metrics)));
    // The gauge's clock is monotonic, never the wall clock: a heartbeat
    // judged on a clock NTP can step would halt a healthy cell.
    let gauge_clock: Arc<dyn Clock> = Arc::new(InstantClock::anchored_at(started));
    let thresholds = Thresholds::new(SPOOL_BUDGET_BYTES, fraction("0.5")?, fraction("0.9")?)?;
    let (gauge, spool_publisher, drain_publisher) =
        qip_edge_node::spool_gauge(thresholds, Arc::clone(&gauge_clock))?;
    let spool_dir = spool_dir(&config.cell_id, &config.storage);
    let spool = Arc::new(
        SegmentLog::open(
            &spool_dir,
            SegmentLogConfig::new(Arc::clone(&gauge_clock)).with_roll_after_bytes(SPOOL_ROLL_BYTES),
        )
        .map_err(|error| {
            Error::invalid(format!(
                "configuration: the spool at {} cannot be opened: {}",
                spool_dir.display(),
                error.message()
            ))
        })?,
    );
    println!(
        "qip-edge-node: spool at {} (budget {} bytes, narrowing at half, halting at nine \
         tenths); journal bound {} unshipped entries",
        spool_dir.display(),
        SPOOL_BUDGET_BYTES,
        journal_bound()?.exhaust_at()
    );
    if !spool_survives_the_machine(&config.storage) {
        eprintln!(
            "qip-edge-node: the spool is in a temporary directory because the storage target \
             has no local root; it does not survive this machine. Set {TARGET_VARIABLE}=engine \
             and {ROOT_VARIABLE} to keep it"
        );
    }
    let (to_relay, from_mirror) = writer::channel(HANDOFF_CAPACITY)?;
    let (to_writer, writer_inbox) = writer::channel(HANDOFF_CAPACITY)?;
    let spool_writer = SpoolWriter::open(
        Arc::clone(&spool),
        writer_inbox,
        spool_publisher,
        Arc::clone(&outbox_telemetry),
        WriterConfig::new(&config.cell_id, started, WRITER_POLL, WRITER_GROUP)?,
    )?;
    let session = spool_writer.session();
    // Before the first pass: the cell numbers orders from one at every start,
    // so the id of a decision chain is scoped by the session this writer just
    // committed, and the writer derives the same id for every record of it.
    cell.set_chain_epoch(session)?;
    // The writer's placement is settled on its own thread before it takes
    // a handoff, and reported back here before anything is served: pinned
    // when a core is named, and a node that cannot have the core it was
    // told to use stops rather than running on whatever the scheduler chose.
    let (placed, placement) = std::sync::mpsc::sync_channel::<Result<Placement>>(1);
    let writer_cpu = config.writer_cpu;
    std::thread::Builder::new()
        .name("qip-spool-writer".to_string())
        .spawn(move || {
            let outcome = match writer_cpu {
                Some(cpu) => pin_current_thread(cpu),
                None => current_placement(),
            };
            let pinned = outcome.is_ok() || writer_cpu.is_none();
            let _ = placed.send(outcome);
            if !pinned {
                return;
            }
            // Returns only once every sender has gone and the spool holds
            // what it received, or with the write the spool refused; either
            // way its heartbeat has stopped and the gauge halts new exposure.
            if let Err(error) = spool_writer.run() {
                eprintln!(
                    "qip-edge-node: the spool writer stopped: {}; new exposure halts on the \
                     stale heartbeat",
                    error.message()
                );
            }
        })
        .map_err(|error| Error::io(format!("cannot start the spool writer: {error}")))?;
    match placement.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(Ok(placement)) => println!(
            "qip-edge-node: spool writer thread {} {} (allowed {:?}, last ran on CPU {})",
            placement.tid,
            match config.writer_cpu {
                Some(cpu) => format!("pinned to CPU {cpu}"),
                None => format!(
                    "not pinned ({WRITER_CPU_VARIABLE} unset): the scheduler may run it on the \
                     decision thread's core"
                ),
            },
            placement.allowed,
            placement.last_cpu
        ),
        // Unpinned, a placement that cannot be read is said and not fatal:
        // nothing was asked of it.
        Ok(Err(error)) if config.writer_cpu.is_none() => eprintln!(
            "qip-edge-node: the spool writer's placement could not be read: {}",
            error.message()
        ),
        Ok(Err(error)) => return Err(error),
        Err(_) => {
            return Err(Error::io(
                "the spool writer did not report its placement within five seconds",
            ));
        }
    }
    let relay = JournalRelay::spawn(
        from_mirror,
        to_writer,
        mirror,
        RelayConfig::new(
            WRITER_POLL,
            std::time::Duration::from_millis(100),
            std::time::Duration::from_secs(5),
        )?,
    )?;
    // What the lake may keep is the retention policy's (R12-DATA-1039): the
    // simulator's own depth by default, and every licensed dataset only as
    // QIP_TICK_RETENTION grants it. The codec is identity unless
    // QIP_TICK_LAKE_CODEC says otherwise (ADR 0113 §3). Both refuse a value
    // they cannot read, here, before the drain starts.
    let retention = qip_edge_node::event_fabric::drain::parse_retention(
        std::env::var(qip_edge_node::event_fabric::drain::RETENTION_VARIABLE)
            .ok()
            .as_deref(),
    )?;
    let lake_codec = qip_storage::lake_codec::SegmentCodec::parse(
        &std::env::var(qip_edge_node::event_fabric::drain::CODEC_VARIABLE).unwrap_or_default(),
    )?;
    println!(
        "qip-edge-node: tick lake keeps {} dataset(s) [{}], segments sealed {:?}",
        retention.len(),
        retention
            .iter()
            .map(|(dataset, right)| format!(
                "{dataset}:{}{}",
                if right.canonical { "canonical" } else { "none" },
                if right.raw { "+raw" } else { "" }
            ))
            .collect::<Vec<_>>()
            .join(", "),
        lake_codec
    );
    // ADR 0181 decision 3 (R12-DATA-9187): lake segments are sized at the
    // seal, one per partition per size or age bound, not one per spool
    // offset. The bounds are put on by the library function, so a test
    // holds them; the blob store is still opened here, as the argument of
    // `LakeSink::new`, the one place the architecture guard admits one.
    let mut sinks: Vec<Box<dyn Sink>> = vec![Box::new(deployed_lake_sink(
        LakeSink::new(
            config.storage.blobs(LAKE_NAMESPACE)?,
            &config.cell_id,
            &config.region,
            retention,
            lake_codec,
        )?,
        Arc::clone(metrics),
    ))];
    // The fabric link's issued certificate under `cas`, held for the life
    // of `run` — which never returns while the node runs — because dropping
    // it stops its renewal loop.
    let mut issued: Option<qip_transport::cas::CasIdentity> = None;
    match config.fabric.take() {
        Some(mut fabric) => {
            // R12-FABRIC-10016: the broker's address from its SRV record when a
            // resolver and zone are configured; the configured endpoint is the
            // last rung, so an unreachable resolver never stops the node.
            if let Some(discovery) =
                qip_edge_node::fabric_discovery::FabricDiscovery::read(&|name| {
                    std::env::var(name).ok()
                })?
            {
                let found = discovery.resolve(&fabric.url, Arc::clone(&clock))?;
                qip_edge_node::fabric_discovery::record_source(metrics, found.source);
                println!(
                    "qip-edge-node: fabric endpoint {} from {}{}",
                    found.url,
                    found.source.as_label(),
                    found
                        .lookup_failure
                        .map(|why| format!(" ({why})"))
                        .unwrap_or_default()
                );
                fabric.url = found.url;
            }
            // ADR 0112: the fabric is a link between Compute Engine
            // processes, so it is mutual TLS with this node's workload
            // certificate unless the deployment is `local` and said
            // `plaintext`. No fallback: hand-placed files that will not load
            // stop the node here; under `cas` the certificate is requested
            // here and renewed on its own thread, off the decision thread,
            // and a CA that cannot be reached leaves the sink's handshakes
            // refused — outcomes wait in the spool — never a plaintext link.
            use qip_transport::tls::{LinkSecurity, TlsSource, WorkloadIdentity};
            let source = qip_transport::tls::link_source(config.deployment, &|name| {
                std::env::var(name).ok()
            })
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
            let link = match &source {
                Some(TlsSource::Files(paths)) => {
                    LinkSecurity::MutualTls(Arc::new(WorkloadIdentity::from_files(paths)?))
                }
                Some(TlsSource::Issued(settings)) => {
                    let started = qip_storage::gcp::workload_certificate::workload_certificate(
                        settings,
                        "qip-edge-node",
                        Arc::clone(&clock),
                    )?;
                    if let Some(error) = started.status().last_error() {
                        eprintln!(
                            "qip-edge-node: no workload certificate yet; the fabric link refuses \
                             until one arrives. The CA said: {error}"
                        );
                    }
                    let link = LinkSecurity::issued(started.identity());
                    issued = Some(started);
                    link
                }
                None => LinkSecurity::Plaintext,
            };
            println!(
                "qip-edge-node: fabric at {} over {}",
                fabric.url,
                link.describe()
            );
            sinks.push(Box::new(fabric.sink(
                &config.cell_id,
                &config.region,
                Arc::clone(&clock),
                &link,
            )?));
        }
        None => println!(
            "qip-edge-node: awaiting {FABRIC_URL_VARIABLE}: the spool drains to the tick lake \
             only, and the journal reaches the configured store through the relay; no fabric \
             partition receives this cell's outcomes"
        ),
    }
    // Lane B108: a peer mesh under `cas` presents the identity CA Service
    // issues. When the fabric already started one it is shared — one key,
    // one certificate, one renewal loop for the process — and otherwise it
    // is started here, held in `issued` for the life of `run` so its renewal
    // loop keeps running and its status reaches the health body. A CA that
    // cannot be reached leaves the mesh's handshakes refused, never a
    // plaintext link.
    if let Some(cas) = config.peers.as_ref().and_then(PeerMesh::cas)
        && issued.is_none()
    {
        let started = qip_storage::gcp::workload_certificate::workload_certificate(
            cas,
            "qip-edge-node",
            Arc::clone(&clock),
        )?;
        if let Some(error) = started.status().last_error() {
            eprintln!(
                "qip-edge-node: no workload certificate yet; the peer mesh refuses handshakes \
                 until one arrives. The CA said: {error}"
            );
        }
        issued = Some(started);
    }
    let drain = Drain::open(
        Arc::clone(&spool),
        sinks,
        drain_publisher,
        Arc::clone(&outbox_telemetry),
        DrainConfig::new(
            std::time::Duration::from_millis(100),
            std::time::Duration::from_secs(1),
            64,
        )?,
    )?;
    // R12-REFLEX-9114: under a fencing lease the drain watches the cell's
    // fence and drains the spool out the first time a held fence stops
    // admitting, inside the margin before a promoted standby's producer
    // epoch fences this one out. A node with no lease has no rollout to
    // drain for, and drains as it always has.
    let drain = match cell.fence().cloned() {
        Some(fence) => drain.spawn_fenced(fence, Arc::clone(&clock))?,
        None => drain.spawn()?,
    };
    // The writer beats on its first loop. Waiting for that beat here is
    // what keeps the cell's first turn from reading a never-beaten gauge as
    // exhausted and journaling a halt nobody caused; a writer that cannot
    // beat within the bound is refused at start, not discovered as a halt.
    let waited = std::time::Instant::now();
    while gauge.read().generation == 0 {
        if waited.elapsed() > std::time::Duration::from_secs(5) {
            return Err(Error::io(
                "the spool writer did not beat within five seconds of starting; a node whose \
                 journal writer is not running must not decide",
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let outbox = Outbox {
        mirror: FabricMirror::new(&config.cell_id, to_relay.clone())?,
        inputs: RecordedInputs::new(to_relay, thresholds, Arc::clone(&outbox_telemetry)),
        gauge,
        session,
    };

    let gateway_seed = match &choice {
        VenueChoice::Simulated { seed } => *seed,
        // A node on the REST adapter runs no pass — the feed refused it at
        // start — so no marker ever carries this value.
        VenueChoice::Live(_) => 0,
    };
    let health_facts = HealthFacts {
        cell: config.cell_id.clone(),
        region: config.region.clone(),
        venues: config.venues.len(),
        halt_flag_path: config
            .halt_flag
            .as_ref()
            .map(|flag| flag.path().display().to_string()),
        storage_target: config.storage.target().as_str().to_string(),
        durable: config.storage.is_durable(),
        started_secs: started.as_secs(),
    };
    let certificate = issued.as_ref().map(qip_transport::cas::CasIdentity::status);
    let snapshot = HealthSnapshot::new(r#"{"turns":0}"#);
    let mut decisions = DecisionLoop::new(
        cell,
        gateway,
        outbox,
        journal_bound()?,
        Arc::clone(&outbox_telemetry),
        MarkerFacts {
            cell: config.cell_id.clone(),
            config_digest,
            gateway_seed,
            binary_version: env!("CARGO_PKG_VERSION").to_string(),
        },
    )?
    .with_threads(Some(relay), Some(drain))
    .with_health(snapshot.clone(), health_facts)
    .with_meter(PassMeter::new(Arc::clone(metrics), PASS_INTERVAL)?);
    if let Some(status) = certificate {
        decisions = decisions.with_certificate(status);
    }
    if let Some(feed) = feed {
        decisions = decisions.with_feed(feed, requoter);
    }
    if let Some(installer) = installer {
        decisions = decisions.with_desk(installer);
    }
    // The peer mesh (ADR 0116): the session and the wire run on threads of
    // their own, and the decision loop holds only the port, which offers and
    // never waits. This is the one node module that may name the link beyond
    // `qip_peer_link::boundary`, because it is the one that spawns it.
    match config.peers.take() {
        Some(mesh) => {
            let settings = &mesh.settings(
                issued
                    .as_ref()
                    .map(qip_transport::cas::CasIdentity::identity),
            )?;
            let (port, local) = qip_peer_link::spawn(settings, Arc::clone(&clock))?;
            println!(
                "qip-edge-node: peer mesh listening on {local} for {} peer(s) over {}; joins an \
                 epoch only with every counterparty's clock measured within {} ms",
                settings.peers.len(),
                settings.security.describe(),
                settings.clock_bound.as_millis()
            );
            decisions = decisions.with_peers(port).with_peer_series(PeerSeries::new(
                Arc::clone(metrics),
                &config.cell_id,
                &config.region,
            ));
        }
        None => println!(
            "qip-edge-node: no peer mesh ({LISTEN_VARIABLE} and {PEERS_VARIABLE} unset): this \
             cell coordinates with no other cell directly, and a cross-region cycle reaches it \
             only through the centre"
        ),
    }
    let plans = match config.plan_path.clone() {
        Some(path) => {
            let (sender, handoff) = ControlHandoff::bounded(PLAN_HANDOFF_CAPACITY)?;
            Some((Some(PlanCompiler::spawn(path, sender)?), handoff))
        }
        None => None,
    };
    decisions = decisions.with_strategies(strategies, plans);
    if let Some(flag) = config.halt_flag.clone() {
        let poller = Poller::spawn(
            flag,
            config.region_wire.clone(),
            POLL_INTERVAL,
            POLL_BOUND,
            Arc::clone(&clock),
        )?;
        // One interval for the first reading, so the first turn applies a
        // reading rather than "not yet published", which reads as engaged.
        // A flag on a hung mount still starts the node — halted, which is
        // the answer for a wire whose state is unknown.
        let waited = std::time::Instant::now();
        while poller.latest().halt.read_at.is_none() && waited.elapsed() < POLL_BOUND {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        decisions = decisions.with_poller(poller);
    }
    if let Some(flag) = config.custody_silence.clone() {
        let custody = CustodyPoller::spawn(flag, POLL_INTERVAL, POLL_BOUND, Arc::clone(&clock))?;
        // As for the halt flag: one interval for the first reading, so the
        // first turn records what the flag said rather than "not yet read",
        // which reads as silenced.
        let waited = std::time::Instant::now();
        while !custody.has_read() && waited.elapsed() < POLL_BOUND {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        decisions = decisions.with_custody_poller(custody);
    }
    match config.rollback.clone() {
        Some(request) => {
            println!(
                "qip-edge-node: policy rollback request at {} ({ROLLBACK_VARIABLE}; write the \
                 sequence to roll away from)",
                request.path().display()
            );
            decisions = decisions.with_rollback(RollbackWire::spawn(request, POLL_INTERVAL)?);
        }
        None => println!(
            "qip-edge-node: no policy rollback control ({ROLLBACK_VARIABLE} unset): the previous \
             payload stays resident and only the centre can move the cell off the current one"
        ),
    }
    if let Some(link) = link {
        decisions = decisions.with_mesh(MeshWorker::spawn(
            link,
            Some(mesh_series),
            Arc::clone(&clock),
            PASS_INTERVAL,
            MESH_CAPACITY,
        )?);
    }

    // One turn before the health surface binds, so the first probe reads a
    // body the decision thread wrote rather than a placeholder.
    decisions.turn(clock.now())?;
    let address = format!("0.0.0.0:{}", config.health_port);
    let listener = TcpListener::bind(&address)
        .map_err(|error| Error::io(format!("cannot bind {address}: {error}")))?;
    health::spawn(listener, Arc::clone(metrics), snapshot, REQUEST_TIMEOUT)?;
    println!(
        "qip-edge-node: health on {address}; a turn every {:?}",
        PASS_INTERVAL
    );

    // The decision thread. Paced by its own timer, so how often the cell
    // decides is a configured number rather than how often something asks
    // whether it is alive.
    loop {
        let began = std::time::Instant::now();
        if let Err(error) = decisions.turn(clock.now()) {
            // A turn that failed is in the journal where the cell refused;
            // the loop keeps turning so the wires and the flush keep running.
            eprintln!("qip-edge-node: a turn failed: {}", error.message());
        }
        if let Some(rest) = PASS_INTERVAL.checked_sub(began.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

/// What a production cell would need that this deployment has not supplied.
///
/// Named rather than faked. A synthetic feed that looked like a venue would
/// make the node appear to work and make the gap invisible.
///
/// The order-entry line is now conditional, because it can genuinely be
/// satisfied: a node that selected the REST adapter has an endpoint and an
/// authenticated session, and repeating "awaiting an order-entry credential"
/// beside a banner naming the venue it just logged on to would train an
/// operator to ignore this list. What replaces it is the adapter's own
/// standing requirements — the ones that hold *even when everything is
/// configured*, the first of which is that nothing in this code can tell a
/// sandbox endpoint from a production one.
fn missing_production_requirements(
    has_mesh_peer: bool,
    has_halt_flag: bool,
    has_arbitrage_strategy: bool,
    feed: Option<FeedChoice>,
    gateway: &NodeGateway,
    strategies: &StrategyInstaller,
    has_requoter: bool,
    has_lease: bool,
) -> Vec<String> {
    let mut missing = vec![
        "QIP_VENUE_FEED_ENDPOINT and its multicast group or session credential".to_string(),
        "QIP_DROP_COPY_ENDPOINT for the independent fill channel".to_string(),
    ];
    match feed {
        // Passes run, and what they price off is said in the same breath:
        // the simulator's book holds what rests there and nothing from any
        // market, so an operator reading a non-zero order count knows what
        // it is a count of.
        Some(FeedChoice::Simulated) => missing.push(format!(
            "a market: {FEED_VARIABLE}={SIMULATED_FEED} runs passes priced off the in-process \
             venue's own resting depth, which holds only what this process rested there"
        )),
        None => missing.push(format!(
            "{FEED_VARIABLE}={SIMULATED_FEED} to run passes at all: without it this node polls \
             its halt, ships its journal and exchanges with the centre, and never decides"
        )),
    }
    if gateway.reaches_a_socket() {
        missing.extend(gateway.required_configuration());
    } else {
        missing.push(format!(
            "an order-entry venue: this cell places against the in-process matching engine and \
             nothing it does reaches a market. Set {ADAPTER_VARIABLE}=rest, the venue's own \
             endpoint, credential and account variables, and {ACKNOWLEDGEMENT_VARIABLE} to the \
             endpoint you mean"
        ));
    }
    if !has_mesh_peer {
        // Named rather than silently tolerated. A detached cell is a valid
        // state and an invisible one is not: this node will keep trading inside
        // the envelope it holds and will never be granted another.
        missing.push(format!(
            "{PEER_VARIABLE} for the central plane: without it this cell publishes no state and \
             receives no capital, and stops when its current envelope expires"
        ));
    }
    if !has_arbitrage_strategy {
        missing.push(format!(
            "{STRATEGY_VARIABLE} for the arbitrage desk: without it the cycle whitelist the \
             centre ships is applied and never priced, and this cell runs strategy programs \
             alone"
        ));
    }
    if strategies.pricing().is_none() {
        // Unset is allowed and deploys nothing: the cell refuses an unpriced
        // deploy, and the alternative — defaulting to one of the two forms —
        // would have this node deciding whether to cross the spread on a
        // strategy nobody priced.
        missing.push(format!(
            "{PRICING_VARIABLE} for the plan's strategies: without it the plan the payload names \
             deploys nothing; set `{MARKETABLE}` or `{REST_AT_MID_PREFIX}<seconds>`"
        ));
    }
    if strategies.plan_path().is_none() {
        missing.push(format!(
            "{PLAN_VARIABLE} for the compiled plan: the payload names the plan by digest, and \
             without a file to read the digest names nothing this node can deploy"
        ));
    }
    if !has_requoter {
        // Unset is allowed and requotes nothing: a resting order stays at
        // the price it was sent until its time to live, however far the
        // touch moves. Said here because a cell whose orders never fill and
        // never move reads as a quiet market rather than a missing policy.
        missing.push(format!(
            "{REPRICE_VARIABLE} for the requote threshold: without it a resting order stays where \
             it was sent until its time to live however far the touch moves; set \
             `<tick>:<ticks>:<bps>`"
        ));
    }
    if !has_lease {
        // A node with no lease is the only owner of its session by
        // assumption, and a standby started beside it with no lease would
        // be a second owner; said here so nobody adds one without a lease.
        missing.push(format!(
            "{LEASE_VARIABLE} for a fenced standby: without it this node runs alone, a restart \
             is its only recovery, and a second node for this cell must not be started"
        ));
    }
    if !has_halt_flag {
        // The broadcast halt shares the mesh's failure. A node with no
        // second wire is a node that a partition leaves unhaltable for as
        // long as its envelope runs, and that is said here rather than left
        // for the incident to discover.
        missing.push(format!(
            "{FLAG_VARIABLE} for the second halt wire: without it the only halt this cell can \
             hear rides the mesh, and a partition that stops the mesh stops the halt with it"
        ));
    }
    missing
}

/// A literal fraction, refused by name if it does not parse rather than
/// unwrapped: a composition root never panics on its own constants.
fn fraction(literal: &str) -> Result<Decimal> {
    Decimal::parse(literal)
        .ok_or_else(|| Error::invalid(format!("the fraction {literal} does not parse")))
}

#[cfg(test)]
mod tests {
    //! R12-MESH-1166: the node boots from `NodeConfig` with the committed
    //! market source and listing register, seeds the simulated venue and
    //! offers the book the tape states.

    #![allow(clippy::panic_in_result_fn, clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use qip_core::{ManualClock, Timestamp, dec};
    use qip_edge_node::edge_quotes::cell_offer;
    use qip_edge_node::feed::SimulatedFeed;
    use qip_edge_node::pass::{PassStats, run_pass};
    use std::collections::BTreeMap;

    fn repo(relative: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../..")
            .join(relative)
    }

    /// Mutations: drop the `seed_venue_from_path` call from `open_venue` and
    /// `cell_offer` holds no quote; drop `register.apply` and the seeding is
    /// refused with no listing permissions; drop the `TAPE_VARIABLE` read in
    /// `NodeConfig::read` and `venue_tape` is `None`, so the venue is unseeded.
    #[test]
    fn a_node_configured_from_the_environment_with_a_venue_tape_offers_a_two_sided_quote()
    -> Result<()> {
        let scratch =
            std::env::temp_dir().join(format!("qip-edge-node-venue-tape-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch)?;
        let key = scratch.join("capital-envelope-key");
        std::fs::write(&key, "a-cell-envelope-key-for-tests")?;
        let journal = scratch.join("journal");
        std::fs::create_dir_all(&journal)?;
        let tape = repo("backend/crates/apps/qip-edge-node/fixtures/dev-venue-tape.jsonl");
        let register = repo("data/edge/listing-register.json");
        let env = BTreeMap::from([
            ("QIP_CELL_ID".to_string(), "test-cell".to_string()),
            ("QIP_CELL_REGION".to_string(), "us-east4".to_string()),
            ("QIP_DEPLOYMENT".to_string(), "local".to_string()),
            ("QIP_VENUES".to_string(), "simulated-1".to_string()),
            ("QIP_REGION_ALLOCATION".to_string(), "1000000".to_string()),
            (
                format!("{ENVELOPE_KEY_VARIABLE}{FILE_SUFFIX}"),
                key.display().to_string(),
            ),
            (TARGET_VARIABLE.to_string(), "engine".to_string()),
            (ROOT_VARIABLE.to_string(), journal.display().to_string()),
            ("QIP_HEALTH_PORT".to_string(), "0".to_string()),
            ("QIP_VENUE_FEED".to_string(), "simulated".to_string()),
            (TAPE_VARIABLE.to_string(), tape.display().to_string()),
            (
                LISTING_REGISTER_VARIABLE.to_string(),
                register.display().to_string(),
            ),
        ]);
        let lookup = |name: &str| env.get(name).cloned();
        let config = NodeConfig::read(&lookup).expect("the committed configuration is admitted");
        assert_eq!(
            config.venue_tape.as_deref(),
            Some(tape.as_path()),
            "the market source variable was not read"
        );
        assert_eq!(
            config.listing_register.as_deref(),
            Some(register.as_path()),
            "the listing register variable was not read"
        );
        assert_eq!(config.feed, Some(FeedChoice::Simulated));

        let venue = config.venues.first().cloned().expect("one venue");
        let choice = VenueChoice::read(&lookup, &venue, false)?;
        let opened = Timestamp::from_secs(1_760_000_000);
        let now = Timestamp::from_secs(1_760_000_010);
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(opened));
        let cell_config = qip_edge_node::cell_configuration(
            &config.cell_id,
            &config.region,
            &config.venues,
            &config.quote_limits,
        )?;
        let NodeAssembly { mut cell, .. } = assembled(&config, cell_config, clock)?;
        let mut gateway = open_venue(&config, &choice, venue.clone(), opened)?;
        let simulated = gateway.simulated_for_feed()?;
        simulated.install_settlement_terms(config.settlement.clone())?;
        let mut feed = SimulatedFeed::new(venue);
        feed.attach_settling(&mut cell, simulated.settlement_terms())?;
        let mut stats = PassStats::default();
        run_pass(&mut cell, simulated, &mut feed, None, &mut stats, now)?;
        let offer = cell_offer(&cell, now);
        assert!(
            !offer.quotes.is_empty(),
            "the seeded venue's book reached no offered quote; the tape was not applied"
        );
        let quote = &offer.quotes[0];
        assert_eq!(
            (quote.venue.as_str(), quote.instrument.as_str()),
            ("simulated-1", "obj-SLICE13"),
            "the offered quote is not for the tape's venue and instrument"
        );
        assert_eq!(
            (quote.bid, quote.ask),
            (dec!("99"), dec!("101")),
            "the offered quote is not the two-sided touch the committed tape seeds"
        );
        let _ = std::fs::remove_dir_all(&scratch);
        Ok(())
    }

    /// The tape source without the register that admits its instruments is
    /// refused at start, naming both variables, never run as an empty source.
    #[test]
    fn a_tape_with_no_listing_register_is_refused_by_name() {
        let env = BTreeMap::from([
            ("QIP_CELL_ID".to_string(), "test-cell".to_string()),
            ("QIP_CELL_REGION".to_string(), "us-east4".to_string()),
            ("QIP_DEPLOYMENT".to_string(), "local".to_string()),
            ("QIP_VENUES".to_string(), "simulated-1".to_string()),
            ("QIP_REGION_ALLOCATION".to_string(), "1000000".to_string()),
            (TARGET_VARIABLE.to_string(), "engine".to_string()),
            (ROOT_VARIABLE.to_string(), "/tmp".to_string()),
            (
                TAPE_VARIABLE.to_string(),
                "/etc/qip/venue-tape.jsonl".to_string(),
            ),
        ]);
        let lookup = |name: &str| env.get(name).cloned();
        let refused =
            NodeConfig::read(&lookup).expect_err("a tape with no listing register was admitted");
        assert!(
            refused.message().contains(TAPE_VARIABLE)
                && refused.message().contains(LISTING_REGISTER_VARIABLE),
            "the refusal does not name both variables: {}",
            refused.message()
        );
    }
}
