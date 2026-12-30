//! The Deep Brain node.
//!
//! Research, causal reasoning, simulation, optimisation and learning: the path
//! that may take minutes and may call a language model.
//!
//! It runs the intelligence loop. What it does *not* do is reach a venue: order
//! submission belongs to the execution path, and the agents this node hosts are
//! checked at start-up to confirm none of them holds a market-touching
//! capability. That check is the first thing this binary does and everything
//! else happens behind it — the node validates, and only then runs.
//!
//! It also refuses to start without a store it can actually write to. The
//! configuration is resolved and proven before the listener is bound, because a
//! deployment that believed it was durable and was not passes every smoke test
//! it has and discovers the truth at the restart.
//!
//! # What it does once it is running
//!
//! Runs a cycle, hands the event log to the chain archive, waits out the rest
//! of the cadence, and repeats. The cadence is minutes rather than
//! milliseconds, and unlike the fast brain this node has *no ceiling on a
//! cycle*: a long cycle here is a deep analysis, so an overrun is counted and
//! printed and is never a fault, never a reason to fail a probe, and never a
//! reason to leave rotation. What can take it out of rotation is having
//! produced nothing at all — see `qip_deepbrain::status::Unready`.
//!
//! The health surface is started *before* the platform is assembled, which is
//! the reverse of the fast brain's order and is deliberate: assembling this
//! platform is not instant, and an orchestrator that probed a node during its
//! own start-up should be told it is alive and warming rather than getting a
//! refused connection.
//!
//! # Stopping it
//!
//! `POST /quiesce` from the node itself, or a configured cycle or time bound.
//! Either way the loop finishes the cycle in flight, stops, and hands the event
//! log to the chain archive. The wait between cycles is interruptible, so a
//! quiesce lands within the cycle in flight rather than within the cadence —
//! which at five minutes would outlast the pod's termination grace period.
//! There is no signal handler: this build has no dependency that could install
//! one, so a `SIGTERM` ends the process where it stands and whatever has not
//! reached the archive is lost. That is why the archive runs after every cycle,
//! and why a pre-stop hook should quiesce.

use qip_core::error::{Error, Result};
use qip_core::{Clock, SystemClock};
use qip_deepbrain::artifacts::{
    MODEL_ARTIFACTS_NAMESPACE, read_model_artifact, write_model_artifact,
};
use qip_deepbrain::config::DeepBrainConfig;
use qip_deepbrain::{health, node, roster};
use qip_financial::universe::Universe;
use qip_kernel::central::HorizonPolicy;
use qip_kernel::compute_routing::ComputeSettings;
use qip_kernel::evidence_removal::SOURCE_REMOVALS_PATH_VARIABLE;
use qip_kernel::{Platform, PlatformConfig};
use qip_market_ingestion::connector::journal::StreamJournal;
use qip_observability::Telemetry;
use qip_observability::metrics::{labels, names};
use qip_risk::limits::{LimitSet, RISK_LIMITS_PATH_VARIABLE};
use qip_risk_engine::autonomy::AutonomyLevel;
use qip_storage::ChainArchive;
use qip_storage::settings::StorageSettings;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// Exit code for a configuration problem, matching `sysexits.h`.
///
/// Distinct from a general failure so an orchestrator can tell "this node was
/// deployed wrong" from "this node broke", and stop restarting the first.
const EX_CONFIG: i32 = 78;

fn main() {
    match run() {
        Ok(()) => {}
        Err(error) if error.message().starts_with("configuration:") => {
            eprintln!("qip-deepbrain: {}", error.message());
            std::process::exit(EX_CONFIG);
        }
        Err(error) => {
            eprintln!("qip-deepbrain: {}", error.message());
            std::process::exit(1);
        }
    }
}

fn run() -> Result<()> {
    // The clock is read once, here, at the boundary. Everything inside takes a
    // timestamp as a parameter, which is what makes a session replayable.
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let started = clock.now();

    // First, and before anything else exists to be undone.
    let cleared = roster::clear(started)?;

    let config = DeepBrainConfig::from_env()?;
    config
        .storage
        .preflight()
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // R12-REASON-7203 (a): the one binary-side consumer of a published reflex
    // package. Before anything is opened or served, every package at the
    // configured path is verified against the trust bundle's model-pack key;
    // an unsigned draft, an altered or one-person package and an expired one
    // each stop the process here. The verified packages are held by this root
    // and handed to no cell (ARCH-001), so the consumer verifies the publish
    // path without widening the reflex lane.
    let reflex_packages = qip_deepbrain::reflex_consumer::verify_from_lookup(
        &|name| std::env::var(name).ok(),
        started,
    )?;
    // The same hand-over that archives the log seals the platform's own
    // orders, fills and verdicts into the Tick/Internal Lake (TICK-065).
    // Opened here, so a lake that cannot be opened stops the process rather
    // than the first archived cycle.
    let archive = ChainArchive::open(config.storage.key_value("event-log")?)?
        .with_outcome_lake(config.storage.blobs(qip_storage::lake::LAKE_NAMESPACE)?);

    // Bound before the platform is assembled: a busy port is a deployment
    // mistake, and finding it after building a platform wastes the start-up.
    let listener = health::bind(&config.health_address)?;
    let bound = listener
        .local_addr()
        .map_err(|error| Error::io(format!("the health listener has no address: {error}")))?;

    // Built here rather than inline at `Platform::new` below, because the
    // health thread starts before the platform does and the scrape surface it
    // serves has to read the same registry the cycle will write to. A second
    // registry made for the health thread would answer every scrape with an
    // empty surface forever, while the platform recorded diligently into one
    // nothing could reach.
    let telemetry = Telemetry::foreground("qip-deepbrain", clock.clone());
    let metrics = telemetry.metrics.clone();
    // A third handle on the same registry, for the cycle-line closure: the
    // model-package series is recorded where the artifact is written, which
    // is in this root and outside the platform the run loop borrows.
    let package_metrics = telemetry.metrics.clone();
    // A second handle on the same three `Arc`s, taken for the same reason the
    // registry handle above is: the drain thread must read the registry the
    // cycle writes to. A `Telemetry::new` of its own would export an empty
    // surface for ever while the platform recorded into one nothing could
    // reach — the defect the comment above describes, one level up again.
    let telemetry_for_export = telemetry.clone();

    let status = Arc::new(Mutex::new(
        qip_deepbrain::status::NodeStatus::opening(&cleared, &config, started)
            .with_metrics(metrics),
    ));
    let stop = Arc::new(AtomicBool::new(false));

    // Serving starts here, before the platform exists. Until the first cycle
    // lands the status reports `warming`, which is exactly what an orchestrator
    // should see: alive, not yet worth consulting.
    {
        let status = status.clone();
        let stop = stop.clone();
        let clock = clock.clone();
        std::thread::Builder::new()
            .name("qip-deepbrain-health".to_string())
            .spawn(move || health::serve(&listener, &status, &stop, &clock))
            .map_err(|error| Error::io(format!("cannot start the health thread: {error}")))?;
    }

    // The kernel is told where its event log goes, so a deployment with a
    // durable path gets a chain that continues across a restart of this process
    // rather than one that begins again at sequence one.
    // The ceiling, read here for the first time — see the same block in
    // qip-fastbrain: `deepbrain.yaml` set QIP_AUTONOMY_CEILING and this binary
    // never read it, so the ConfigMap presented a control that did nothing.
    // `deployable` refuses a live level rather than quietly lowering it.
    //
    // The §23.4 horizon policy, read here for the same reason: nothing in
    // this workspace ever called `PlatformConfig::with_central` outside a
    // test, so `CentralPlane::arm_horizons` refused to arm on every deployed
    // cycle for want of a policy rather than for want of a claim. Only the
    // reading happens here; the `CentralConfig` it is overlaid onto is built
    // by `assembly::central_config`, inside `assemble`, so the envelope terms
    // the node signs under are the ones a test of `assemble` reads
    // (R12-GCP-8106). Absent, this changes nothing; malformed, it stops the
    // process rather than arming the gate on a policy nobody actually stated.
    let central_horizons = load_central_horizons()?;
    // The compute router's arms (R12-QUANT-4052, 7016, 7206): read here, the
    // one root that runs the slow lane, and nowhere else — the fast brain is
    // the reflex path and attaches nothing. Unset is the classical router
    // every deployment ran before; `simulated` attaches the in-tree
    // simulator behind the asynchronous gateway, so the dispatch gate, the
    // gateway and the classical verification of a returned candidate run in
    // this process. An unknown value stops it, exit 78.
    let (platform_config, compute) = with_compute_settings(
        &|name| std::env::var(name).ok(),
        PlatformConfig::default()
            .with_event_log(config.event_log.clone())
            .with_live_ceiling(AutonomyLevel::deployable(
                std::env::var("QIP_AUTONOMY_CEILING").ok().as_deref(),
            )?)
            .with_desk_chain(qip_deepbrain::node::DESK_CHAIN)
            // The committed counterfactual arms (R12-CAPITAL-4091, decision
            // 17); a declaration that does not load stops the process.
            .with_counterfactual_alternatives(
                qip_kernel::counterfactual_alternatives::CounterfactualAlternatives::committed()?,
            ),
    )?;
    // The desk mandate's risk tolerance (ADR 0405): unset is the operator's
    // limits exactly, and an unreadable value stops the process here, before
    // a platform is assembled on it.
    let (platform_config, tolerance_banner) =
        with_desk_risk_tolerance_from(platform_config, &|name| std::env::var(name))?;
    println!("  risk tolerance:   {tolerance_banner}");
    // A committed tape, opened before the platform exists because the
    // platform's clock has to be the tape's: opportunities expire at tape
    // time, and a router asked for a latency budget from the wall clock
    // against a deadline in 2025 would refuse every panel as already late.
    // Refused beside a replay — two recordings on two clocks — and refused
    // when it outlasts the roster's review interval, for the reason
    // `roster::refuse_tape_beyond_review` gives.
    let replay_path = std::env::var("QIP_DEEPBRAIN_REPLAY_PATH")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let mut tape_feed = match (&config.tape_path, &replay_path) {
        (Some(_), Some(_)) => {
            return Err(Error::invalid(
                "configuration: both QIP_DEEPBRAIN_REPLAY_PATH and QIP_DEEPBRAIN_TAPE_PATH are \
                 set. A replay runs on the wall clock and a tape on its own; unset one of them",
            ));
        }
        (Some(path), None) => {
            let tape = qip_market_ingestion::tape::Tape::open(path)
                .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
            roster::refuse_tape_beyond_review(&tape, started)
                .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
            Some(qip_market_ingestion::tape::TapeFeed::new(tape))
        }
        (None, _) => None,
    };
    // Everything operational — the health surface, the run bound, telemetry
    // timestamps — stays on the wall clock, which is what an operator is on.
    let platform_clock: Arc<dyn Clock> = match &tape_feed {
        Some(feed) => feed.clock(),
        None => clock.clone(),
    };
    let context = qip_core::Context::new(platform_clock, platform_config.seed);
    let ceiling = platform_config.autonomy_ceiling.to_string();
    // The universe this node sizes against, read and journaled before the
    // platform exists — see `load_universe` for why an unset path is a
    // refusal and not an empty universe.
    let catalogue = load_universe(&config.storage, started)?;
    // The coverage detector's view of the universe, taken before the
    // universe moves into the platform, which does not hand it back.
    // Per asset class, venue and geography (R12-EXPAND-6065).
    let research_coverage = qip_expansion::detectors::coverage_universe(&catalogue.universe);
    // The Hedge Brain searches the catalogue this node sizes against; an
    // empty list planned no hedge in any binary (R12-RISK-4106).
    let platform_config = platform_config.with_hedge_candidates(
        qip_kernel::config::paper_hedge_candidates(&catalogue.universe),
    );
    // Where idle cash may rest, if an operator declared a shelf (ADR 0159).
    let platform_config = match load_yield_shelf()? {
        Some(shelf) => platform_config.with_yield_shelf(shelf),
        None => platform_config,
    };
    // The language model the organisation narrates through (ADR 0037): the
    // hosted adapter first when the configuration names one *and* the
    // preconditions in `language.rs` are met — a provider pinned, its terms
    // attested by a named operator, a credential resolved — and the
    // deterministic model in every case. Assembled here, in the one root
    // permitted to, and handed to the kernel rather than reached for inside
    // it, so the kernel's own constructor stays the deterministic one every
    // other root and every test uses.
    let language_model = qip_deepbrain::language::assemble(&config)?;
    // The limit set, read once here and never again: a bound reaches a
    // running process through this file and nothing else (ADR 0061).
    let (limits, limits_banner) = load_risk_limits()?;
    // The model provider (ADR 0083 §4), handed in here as the language
    // model is: the in-tree provider serves the four forms this platform
    // trains and nothing else, and the kernel's own constructor holds one
    // that serves nothing, so a platform a test builds promotes no model.
    // The synthetic arm's demo exchange, built before the platform so the
    // platform is assembled over the instruments it prices (R12-REASON-3057):
    // the demo's dated future was observed on every cycle and listed in no
    // universe the platform held, so the contract rule had nothing to read.
    // The same environment becomes the evolution engine's adapter below.
    let (platform_universe, mut synthetic_arm) = qip_deepbrain::reference::node_assembly(
        catalogue.universe,
        tape_feed.is_some(),
        replay_path.is_some(),
        platform_config.seed,
        config.cycle_interval,
        clock.now(),
    )?;
    // The trust root, before anything is served: install the operator's
    // envelope key when the deployment provides one, and refuse to run
    // live-capable on the seed-derived default. See `trust.rs` for why a
    // refusal and not a warning.
    //
    // Read through `qip_core::secret`, so the deployment may supply the key in
    // a file rather than in the process environment. That is what the Secret
    // Manager CSI driver projects into the pod, and a signing key in
    // `/proc/<pid>/environ` is one every child process and every crash dump
    // also has.
    let envelope_key =
        qip_core::secret::from_environment(qip_deepbrain::trust::ENVELOPE_KEY_VARIABLE)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // ADR 0110 decision 5: which deployment this is, named and never
    // inferred. Absent is refused, so a deployment that forgot to say what it
    // is cannot run on the seed-derived key the way a developer's machine may.
    // And `local` is refused where the platform's own markers show this is
    // deployed — Cloud Run's `K_*`, the GCE DMI name — so the one value that
    // relaxes the guards cannot be set by an environment edit on a revision.
    let deployment = qip_core::deployment::Deployment::parse_observed(
        std::env::var(qip_deepbrain::trust::DEPLOYMENT_VARIABLE)
            .ok()
            .as_deref(),
        &qip_core::deployment::DeploymentMarkers::observe(
            &|name| std::env::var(name).ok(),
            std::fs::read_to_string(qip_core::deployment::COMPUTE_ENGINE_PRODUCT_FILE)
                .ok()
                .as_deref(),
        ),
    )
    .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // Operating permission at promotion (R12-GOV-6116, ADR 0155 section 22
    // as amended): the committed paper seed the image carries, armed for the
    // catalogue this node sizes against; the repository copy only under
    // QIP_DEPLOYMENT=local. Unreadable or empty stops the process, exit 78.
    // Armed for the foundry's venue too: every strategy it mints is declared
    // there (decision 33.326). One function, so the tests build what runs.
    let promotion_eligibility = match qip_deepbrain::assembly::armed_promotion_register(
        qip_kernel::central::PromotionEligibility::seed_path(
            std::env::var("QIP_DEPLOYMENT").ok().as_deref(),
        ),
        &platform_universe,
    ) {
        Ok(armed) => armed,
        Err(error) => {
            eprintln!("qip-deepbrain: {}", error.message());
            std::process::exit(EX_CONFIG);
        }
    };
    let qip_deepbrain::assembly::Assembled {
        mut platform,
        brains,
        provenance,
    } = qip_deepbrain::assembly::assemble(qip_deepbrain::assembly::Inputs {
        config: platform_config,
        context,
        telemetry,
        universe: platform_universe,
        limits,
        language_model: language_model.chain.clone(),
        envelope_key,
        deployment,
        central_horizons,
        promotion_eligibility: Some(promotion_eligibility),
    })?;

    // The survival policy, before anything is served (R12-CAPITAL-4089): the
    // hedge capacity and emergency reserve every construction withholds, and
    // the survival ceiling the Risk Gate reads re-derived under them at once.
    // The Brain Registry (R12-EXPAND-6058) is built inside `assemble`, over the
    // organisation the platform just convened: an agent on the roster without a
    // valid entry stops the process before anything runs.
    println!(
        "  brain registry:   {} brain(s), {} competency domain(s) on record",
        brains.len(),
        brains.scopes().len()
    );
    let survival_banner = apply_survival_policy(&mut platform)?;
    println!("  survival:         {survival_banner}");
    // Where a promoted model's artifact goes (ADR 0083 §5): the registry is
    // a library and performs no I/O, `Platform::promote_model` hands back
    // the digest-named bytes, and this root writes them under its own
    // storage beside the event log that holds the promotion record. Opened
    // before anything runs, so a store that cannot be opened stops the
    // process rather than the first promotion.
    //
    // A blob store: `key_value` refuses the Cloud Storage target for this
    // content (MODEL-052).
    let model_artifacts = config.storage.blobs(MODEL_ARTIFACTS_NAMESPACE)?;

    // R12-GOV-6121: a deployed process states the commit it was built from,
    // or it does not start — every decision it journals would otherwise name
    // code nobody can check out (`qip_kernel::decision_record`).
    // The desk's fills, shipped to qip-ledgerd on this process's own chain
    // after every cycle. Unset QIP_FABRIC_URL: loud, and bounded by the feed.
    let (mut desk_shipper, _desk_certificate) = qip_desk_ship::build(
        "qip-deepbrain",
        qip_deepbrain::node::DESK_CHAIN,
        deployment,
        &clock,
        &|name| std::env::var(name).ok(),
    )?;
    println!("  {}", desk_shipper.banner());
    // R12-AMBIENT-10108: the ambient mesh's research and opportunity tasks,
    // published to the P3 research stream. Unset QIP_FABRIC_URL: absent, and
    // the banner says so; set: the endpoint, token and catalogue grant are
    // checked at start, and each cycle's activated research pathways go out
    // from the cycle reporter below.
    let (mut ambient_tasks, _ambient_certificate) =
        qip_deepbrain::ambient_tasks::build(deployment, &clock, &|name| std::env::var(name).ok())?;
    println!(
        "  ambient tasks:    {}",
        qip_deepbrain::ambient_tasks::banner(ambient_tasks.as_ref())
    );
    qip_kernel::decision_record::require_source_commit(deployment)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // The durable trial book, on the same storage the event log archives to.
    // The factory the plane was built with charges holdout evaluations to an
    // in-process book, so until this call every restart forgot every
    // family's lifetime trial count — the per-run accounting the deflated
    // Sharpe gate is corrected against and the one the blueprint forbids.
    // Opened after the plane is hardened, and carried across by
    // `set_central` if it ever were not. A journal that does not verify
    // stops the process here: a count rebuilt over a broken chain is the
    // understated count the chain exists to catch.
    platform
        .open_trial_book(config.storage.key_value("trial-book")?, "trial-book")
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;

    // The breadth plan (R12-EXEC-5080, R12-EVENT-5082…, R12-COMMERCE-5090…):
    // the Market Factory, event markets and commerce research, installed
    // before the first cycle so DISCOVER and SIMULATE run them from the
    // start. Unset is none of it; a plan that cannot be honoured stops the
    // process here with exit 78 — see `qip_deepbrain::breadth`.
    // On the platform's clock, not the wall's: under a tape the synthetic
    // sources must start at tape time or their first reading would lie in a
    // future the tape never reaches.
    let breadth_at = platform.context().now();
    // Re-read each cycle, so revoking a market permission in the plan file
    // reaches the factory's validity monitor (R12-EXEC-5081).
    let mut permission_watch =
        qip_deepbrain::breadth::PermissionWatch::from_lookup(&|name| std::env::var(name).ok());
    let breadth = qip_deepbrain::breadth::install(
        &mut platform,
        &|name| std::env::var(name).ok(),
        breadth_at,
    )?;
    // Owner decision 33.317: a deferred factory is on the health body from
    // the first answer, not from the first cycle.
    match status.lock() {
        Ok(mut guard) => qip_deepbrain::breadth::observe_factory(&mut guard, &platform),
        Err(poisoned) => {
            qip_deepbrain::breadth::observe_factory(&mut poisoned.into_inner(), &platform)
        }
    }

    // Takedowns and opt-outs, before anything is polled or served: the log
    // may hold a source whose publisher has since withdrawn it.
    let removals_at = platform.context().now();
    println!(
        "  source removals:  {}",
        apply_source_removals(&mut platform, removals_at)?
    );

    // The Cloud Monitoring push (ADR 0121, R12-OBS-9143): nothing scrapes a
    // Cloud Run service, so this process pushes its own registry. Off unless
    // QIP_METRICS_EXPORT_PROJECT names a project — the default everywhere,
    // because no route to the API, no metricWriter grant and no re-pointed
    // alert policy exist yet — and refused here, before anything is served,
    // when it is named badly. The token is the metadata server's, the same
    // credential path the KMS signer uses; nothing is minted in-process. The
    // handle must outlive the serve loop: dropping it stops the thread.
    let metrics_push = qip_telemetry_drain::cloud_monitoring::start(
        &|name| {
            qip_telemetry_drain::cloud_monitoring::reads(name)
                .then(|| std::env::var(name).ok())
                .flatten()
        },
        &telemetry_for_export,
        clock.clone(),
        &|| {
            Arc::new(qip_storage::gcp::auth::MetadataServerTokens::new(
                clock.clone(),
            ))
        },
    )?;

    // The OpenObserve drain (ADR 0028): absent configuration means this
    // process's telemetry stays where it already is, on /metrics on the health
    // port bound above. Set means a thread starts that POSTs this node's
    // metrics and spans on an interval. Refused here, before the banner, so a
    // deployment that got the configuration wrong exits 78 rather than
    // starting and draining nowhere; and see `openobserve`'s module doc for
    // why nothing this process can reach answers on the other end today.
    let openobserve_config = qip_deepbrain::openobserve::from_env()?;
    // Bound rather than discarded: `DrainHandle::drop` stops the loop, so a
    // `_` pattern here would start the thread and stop it on the same line.
    // This binding must outlive `node::run` below.
    let _openobserve_drain = match &openobserve_config {
        Some(config) => Some(qip_deepbrain::openobserve::spawn(
            telemetry_for_export,
            config.clone(),
            clock.clone(),
        )?),
        None => None,
    };

    // Read once, immediately after assembly, and carried through the run. It is
    // the boundary between what this process inherited from a previous run's
    // log and what it is itself accountable for handing to the archive.
    let inherited = platform.inherited_through();

    banner(
        provenance,
        &config,
        &cleared,
        &platform,
        &ceiling,
        bound,
        &archive,
        inherited,
        &limits_banner,
        reflex_packages
            .as_ref()
            .map(|(dir, loaded)| (dir.as_path(), loaded.len())),
    );
    // Which model is active, by name, and never the credential: the adapter's
    // token redacts in Debug and `describe` prints only what was configured.
    // When a provider was named and withheld, this line is where an operator
    // learns which precondition is missing and which variable supplies it.
    println!("  language model:   {}", language_model.describe());
    println!("  compute routing:  {}", compute.describe());
    println!("  tool registry:    {}", language_model.describe_tools());
    match &breadth {
        Some(lines) => {
            for line in lines {
                println!("  breadth:          {line}");
            }
        }
        None => println!(
            "  breadth:          none ({} is not set); no market factory, event-market or \
             commerce source runs",
            qip_deepbrain::breadth::PLAN_VARIABLE
        ),
    }
    println!(
        "  universe:         {}; sector and country buckets are fed from it. Note ADR 0027: under the \
         conservative default the first desk order into an empty book is refused by \
         sector-concentration, and the decision is the risk desk's, not this process's",
        catalogue.manifest.describe()
    );
    match &openobserve_config {
        Some(config) => println!("  openobserve:      draining to {}", config.describe()),
        None => println!(
            "  openobserve:      not draining ({} is not set); telemetry stays local to \
             /metrics on the health port",
            qip_deepbrain::openobserve::URL_VARIABLE
        ),
    }
    match &metrics_push {
        Some((config, _)) => println!("  cloud monitoring: pushing to {}", config.describe()),
        None => println!(
            "  cloud monitoring: not pushing ({} is not set); metrics stay on this process's \
             /metrics",
            qip_telemetry_drain::cloud_monitoring::PROJECT_VARIABLE
        ),
    }

    // The evolution engine, and the research node's first data source. The
    // adapter is the synthetic exchange, seeded from the platform so a session
    // reproduces; QIP_DEEPBRAIN_REPLAY_PATH swaps in a recording. The engine
    // also feeds Platform::observe — before it, this node ran every cycle
    // blind and its own cycle lines said so.
    let evolution_config =
        qip_deepbrain::evolution::EvolutionConfig::from_lookup(&|name| std::env::var(name).ok())
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // The match produces the engine rather than a boxed adapter, because the
    // synthetic branch needs the environment *before* it is boxed: the
    // reference universe is derived from the exchange's own instrument list,
    // and once the environment is behind `dyn DataAdapter` that list is
    // unreachable.
    let tape_summary = tape_feed.as_ref().map(|feed| {
        let tape = feed.tape();
        let (first, last) = tape
            .span()
            .map_or((String::new(), String::new()), |(first, last)| {
                (first.to_rfc3339(), last.to_rfc3339())
            });
        format!(
            "{} observation(s) across {} instrument(s) in {} period(s), {first} to {last}; tape \
             time drives the platform clock, one period per cycle, and the cadence wait is \
             skipped",
            tape.len(),
            tape.instruments().len(),
            tape.periods()
        )
    });
    let mut evolution = match (tape_feed.take(), replay_path.as_deref()) {
        // The tape carries the catalogue's own instruments, so the reference
        // universe is the catalogue, read again for the engine: `Universe`
        // moved into the platform above, and the manifest record it writes
        // a second time is the same record.
        (Some(feed), _) => qip_deepbrain::evolution::EvolutionEngine::new(
            evolution_config,
            Box::new(feed),
            qip_deepbrain::evolution::CardProvenance::Replayed,
            platform.config().seed,
            load_universe(&config.storage, started)?.universe,
        )?,
        (None, Some(path)) => {
            let replay = qip_market_ingestion::replay::ReplayAdapter::open("replay", path)?;
            // A replay that says which shipped connector it was recorded
            // from is run through that connector's own licensing gate here,
            // and held open for every learning round: the campaign then
            // researches through the *replayed* door under the connector's
            // admission (ADR 0057, amended). The file's claim is a claim;
            // the gate is the admission; and the bytes are never a vendor —
            // the replayed door counts for nothing toward rule 31, because
            // nothing about a file proves the vendor served its contents.
            // The adapter refuses a file whose records the named connector
            // never ships, so a bars file headed with a ticker connector
            // stops the process here rather than being researched under
            // that connector's licence. A replay that says nothing reports
            // `Restricted` and every learning round is refused at the
            // campaign's door, per subject, with the reason on the round
            // line — the node keeps cycling.
            let (adapter, admission) = match replay.recorded_from().map(str::to_string) {
                Some(source) => {
                    let manifest = qip_market_ingestion::connector_feed::shipped_manifest(&source)?;
                    let (admission, decision) =
                        qip_data_finder::admission::StandingAdmission::open(
                            platform.config().registration_registry()?,
                            &source,
                            manifest.licensing,
                            clock.now(),
                        )?;
                    println!(
                        "  replay:           recorded from {source}, {}; the learning round \
                         researches through the replayed door under this admission, re-asked \
                         every round, and replayed bytes count for no vendor",
                        decision.describe()
                    );
                    (
                        replay.as_recorded_from(&source, manifest.licensing)?,
                        Some((admission, manifest)),
                    )
                }
                None => {
                    println!(
                        "  replay:           names no `# recorded-from:` source, so it reports \
                         {:?}; every learning round will be refused at the campaign's door, per \
                         subject, and the refusal is on the round line (ADR 0057)",
                        replay.licensing()
                    );
                    (replay, None)
                }
            };
            let engine = qip_deepbrain::evolution::EvolutionEngine::new(
                evolution_config,
                Box::new(adapter),
                qip_deepbrain::evolution::CardProvenance::Replayed,
                platform.config().seed,
                // The replay path has no reference-data source — a tape
                // carries bars, not listings — so this is empty and the
                // loop's backtests refuse every candidate with "no fill"
                // rather than register a flat equity curve as evidence.
                // That refusal is the point: before it, an empty universe
                // rejected every order silently and the gate scored the
                // resulting flat line as a real holdout. A reference source
                // derived from the tape's own instruments is what would turn
                // the loop on here, and until then the replay path is
                // visibly off rather than invisibly producing nothing.
                Universe::new(),
            )?;
            match admission {
                Some((admission, manifest)) => engine.with_standing_admission(admission, manifest),
                None => engine,
            }
        }
        (None, None) => {
            // One instrument list for prices and reference data alike, with
            // provenance and licensing stamped synthetic. Deriving the
            // universe from the environment rather than declaring a second
            // one is what keeps the two from drifting — a listing the
            // exchange does not price, or a price the universe does not
            // list, would each turn the loop quietly off again. The
            // environment is the one the platform's universe was merged
            // from above, so the two cannot disagree either.
            let environment = synthetic_arm.take().ok_or_else(|| {
                Error::invalid(
                    "the synthetic arm's environment was not built before the platform; this is \
                     an assembly defect, refusing to start on a second, different demo exchange",
                )
            })?;
            qip_deepbrain::evolution::EvolutionEngine::over_synthetic(
                evolution_config,
                environment,
                platform.config().seed,
                clock.now(),
            )?
        }
    };
    println!(
        "  evolution:        {}",
        if evolution.enabled() {
            "searching on its cadence; candidates register at the bottom rung and never promote themselves"
        } else {
            "disabled (QIP_DEEPBRAIN_EVOLUTION_EVERY=0)"
        }
    );
    if let Some(summary) = &tape_summary {
        println!("  tape:             {summary}");
    }

    // Source discovery (§7.4-§7.6.2): `Platform::assess_sources` wraps
    // `qip_data_finder::DataFinder::assess`, which was built, tested and
    // reached by nothing outside this crate's own tests and
    // `qip-acceptance`'s end-to-end suite before this. The candidate
    // catalogue is stated by an operator, in the same shape the universe and
    // the capital-fabric declaration already are — this node discovers
    // nothing on its own — and each entry names the reviewed egress route
    // its source is probed through (ADR 0060): the proxy is a reverse proxy,
    // so a candidate without a route is one the node cannot reach, and the
    // catalogue refuses such an entry at load rather than filing the source
    // as unreachable for a reason that reads as the publisher's fault.
    // Absent configuration means this process assesses nothing, which is the
    // honest state for a deployment that has not been given a catalogue —
    // unlike the universe above, an empty source catalogue starves no
    // control, and refusing to start over it would stop a node that has
    // every other input it needs.
    let discovery_config =
        qip_deepbrain::discovery::DiscoveryConfig::from_lookup(&|name| std::env::var(name).ok())
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let source_candidates = load_source_candidates(started)?;
    println!(
        "  discovery:        {}",
        if discovery_config.every_cycles == 0 {
            "disabled (QIP_DEEPBRAIN_DISCOVER_EVERY=0)".to_string()
        } else {
            format!(
                "every {} cycle(s) against {} catalogued candidate(s), each probed through \
                 the egress route its entry names (ADR 0060)",
                discovery_config.every_cycles,
                source_candidates.len()
            )
        }
    );
    // Entity profiles turn each discovery target into tagged queries
    // (R12-DATA-2016); unset, no target generates one and the pass says so.
    let discovery_profiles = load_discovery_profiles()?;
    println!(
        "  discovery queries: {}",
        if discovery_profiles.is_empty() {
            "none (QIP_DEEPBRAIN_DISCOVERY_PROFILES_PATH unset)".to_string()
        } else {
            format!("{} profiled entit(y/ies)", discovery_profiles.len())
        }
    );
    evolution = evolution.with_discovery(
        qip_deepbrain::discovery::DiscoveryDesk::new(discovery_config, source_candidates)
            .with_profiles(discovery_profiles),
    );
    // The catalogued connectors this node polls beside its own stream, each
    // through the licensing gate before any socket, each with its stream's
    // durable record opened before the first poll — see
    // `qip_deepbrain::connectors` for why the arm is additive here and why
    // this is the one brain that can reach the vendor its manifest names
    // (ADR 0024). None in every environment today.
    let mut connector_banner = Vec::new();
    // What the tick lake may keep per licensing class, when the operator has
    // read the terms and said so; unset, no arm captures. Read before any
    // arm opens so a malformed value stops the process with nothing to
    // release.
    let tick_lake =
        qip_deepbrain::connectors::TickLakeSettings::from_lookup(&|name| std::env::var(name).ok())
            .map_err(configuration)?;
    // How often each arm re-fetches the extents the ledger holds from it
    // (R12-DATA-1037); 0 when unset, and a value that is not a cycle count
    // stops the process before an arm opens.
    let refetch_every = qip_deepbrain::connectors::refetch_every(&|name| std::env::var(name).ok())
        .map_err(configuration)?;
    evolution = evolution.with_refetch(refetch_every);
    // The Source Manifest Registry (R12-DATA-8014): every manifest a
    // connector arm accepts is also written to Spanner when a database is
    // named; none named is off, and half a name stops the process here.
    if let Some(sink) = qip_deepbrain::manifest_registry::from_lookup(
        &|name| std::env::var(name).ok(),
        clock.clone(),
    )
    .map_err(configuration)?
    {
        println!("  manifest registry: accepted source manifests are kept in Spanner");
        evolution = evolution.with_manifest_sink(sink);
    }
    // How often each connector is scored on incremental information gain
    // and realised contribution against the own stream (R12-DATA-2022,
    // 2025, 1105); on by default (R12-EXPAND-6027, R12-EVID-8108), and an explicit 0
    // attaches no desk.
    let source_alpha_every =
        qip_deepbrain::source_alpha::source_alpha_every(&|name| std::env::var(name).ok())
            .map_err(configuration)?;
    evolution = evolution.with_source_alpha(source_alpha_every);
    // Read the scores back off the log, so a restart does not forget what a
    // source was scored (R12-EVID-8108).
    let restored_scores = evolution
        .restore_source_alpha(&platform)
        .map_err(|error| Error::invalid(format!("source alpha: {}", error.message())))?;
    println!("  source alpha:     restored {restored_scores} score(s) from the log");
    println!(
        "  source alpha:     {}",
        if source_alpha_every == 0 {
            format!(
                "disabled ({}=0)",
                qip_deepbrain::source_alpha::SOURCE_ALPHA_EVERY_VARIABLE
            )
        } else {
            format!("every {source_alpha_every} cycle(s), each connector against the own stream")
        }
    );
    println!(
        "  re-fetch:         {}",
        if refetch_every == 0 {
            format!(
                "disabled ({}=0 or unset)",
                qip_deepbrain::connectors::REFETCH_EVERY_VARIABLE
            )
        } else {
            format!(
                "every {refetch_every} cycle(s), up to {} extent(s) per connector, through the \
                 connector's own transport",
                qip_deepbrain::connectors::REFETCH_BUDGET
            )
        }
    );
    // Whether each arm keeps the knowledge packs its polls derive
    // (R12-DATA-1041); off unless the operator says `store`, and anything
    // else stops the process before an arm opens.
    let knowledge_packs =
        qip_deepbrain::connectors::knowledge_packs_enabled(&|name| std::env::var(name).ok())
            .map_err(configuration)?;
    if let Some(settings) = &config.connector_feed {
        let registrations = platform
            .config()
            .registration_registry()
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
        for source_id in &settings.source_ids {
            // The prefix names the seam; the class stays the connector's
            // own. Until 2026-09-12 both failures below were relabelled
            // `invalid`, so a proxy that was not listening — `unavailable`,
            // a deployment fact — read as a configuration value nobody
            // could find wrong.
            //
            // And each failure releases what was opened before it: the
            // arms already handed to `evolution`, and — for a store or
            // journal failure — the arm just opened and not yet handed
            // over. Until 2026-09-12 both `?`s returned past every session
            // `open` had acquired. What leaks today is process-local, since
            // every shipped connector's `shutdown` is the trait's no-op;
            // the invariant is that no exit skips the release, so the first
            // connector whose `connect` holds a vendor session is not the
            // one that discovers which exits do.
            let mut arm = match qip_deepbrain::connectors::ConnectorArm::open(
                source_id,
                &settings.base_url,
                &registrations,
                platform.config().seed,
                clock.now(),
            ) {
                Ok(arm) => arm,
                Err(error) => {
                    return Err(with_release(
                        configuration(error),
                        evolution.shutdown_connectors(clock.now()),
                    ));
                }
            };
            // The lake the arm seals its released market events into, one
            // writer per arm over the node's one lake namespace. A store
            // that cannot be opened releases what is open, like the journal
            // failure below.
            if let Some(lake) = &tick_lake {
                match config
                    .storage
                    .blobs(qip_storage::lake::LAKE_NAMESPACE)
                    .and_then(|store| lake.writer(store))
                {
                    Ok(writer) => arm = arm.with_tick_lake(writer),
                    Err(error) => {
                        let release = fold_releases(
                            arm.shutdown(clock.now()),
                            evolution.shutdown_connectors(clock.now()),
                        );
                        return Err(with_release(configuration(error), release));
                    }
                }
            }
            if knowledge_packs {
                match config
                    .storage
                    .blobs(qip_deepbrain::connectors::KNOWLEDGE_PACK_NAMESPACE)
                {
                    Ok(store) => arm = arm.with_knowledge_packs(store),
                    Err(error) => {
                        let release = fold_releases(
                            arm.shutdown(clock.now()),
                            evolution.shutdown_connectors(clock.now()),
                        );
                        return Err(with_release(configuration(error), release));
                    }
                }
            }
            let journaled = config
                .storage
                .key_value(StreamJournal::NAMESPACE)
                .and_then(|store| arm.journal_to(store).map_err(configuration));
            let resumed = match journaled {
                Ok(resumed) => resumed,
                Err(error) => {
                    // Both released, and both failures named if both fail:
                    // the arm's own before the earlier arms', so one arm
                    // that cannot stop does not keep the others open, and
                    // an operator reading a double-failure exit is not told
                    // about only one of the two dead sessions. Until
                    // 2026-09-12 this was `.and()`, which runs both releases
                    // (its argument is evaluated regardless) but reports
                    // only the earlier one's error when the earlier one
                    // fails — `fold_releases` keeps both texts instead.
                    let release = fold_releases(
                        arm.shutdown(clock.now()),
                        evolution.shutdown_connectors(clock.now()),
                    );
                    return Err(with_release(error, release));
                }
            };
            connector_banner.push(format!(
                "  connector:        {}; evidence forwarded to the world fabric every poll; {}; \
                 {}; {}",
                arm.describe(),
                if knowledge_packs {
                    "knowledge packs kept when smaller than their source"
                } else {
                    "no knowledge packs kept (QIP_DEEPBRAIN_KNOWLEDGE_PACKS unset)"
                },
                match &tick_lake {
                    Some(lake) => format!(
                        "ticks sealed into the lake for {:?}",
                        lake.retention.keys().collect::<Vec<_>>()
                    ),
                    None => format!(
                        "no tick lake ({} unset)",
                        qip_deepbrain::connectors::TICK_LAKE_RETENTION_VARIABLE
                    ),
                },
                match resumed {
                    0 => "nothing resumed, so this is a first session (or the last checkpoint \
                          carried nothing) and the next poll republishes whatever the source \
                          re-serves"
                        .to_string(),
                    resumed => format!(
                        "{resumed} fingerprint(s) resumed from the previous session, so a \
                         redelivery of them is absorbed rather than republished"
                    ),
                }
            ));
            evolution = evolution.with_connector(arm);
        }
    }
    for line in &connector_banner {
        println!("{line}");
    }
    // Every learning round's window is assembled through a fetch campaign
    // (§22.4), and the manifest a closed campaign leaves behind goes to the
    // platform's event log under its own permanently retained topic — the
    // log the archive below seals — and nowhere else. A second copy in the
    // node's key-value store was two claims about one fact.

    // The research loop (expansion engine, ambient mesh, value of
    // information) and the operations loop (AIOps graph, incidents,
    // runbook-only remediation, critical-path objectives). See
    // `research.rs` and `operations.rs` for what each may and may not do;
    // neither holds a `&mut Platform`.
    let research_config =
        qip_deepbrain::research::ResearchConfig::from_lookup(&|name| std::env::var(name).ok())
            .map_err(configuration)?;
    println!(
        "  curiosity sentinel: {} ({})",
        if research_config.curiosity_sentinel {
            "on"
        } else {
            "off"
        },
        qip_deepbrain::research::CURIOSITY_SENTINEL_VARIABLE
    );
    println!(
        "  opportunity sentinels: {} ({})",
        if research_config.opportunity_sentinel {
            "on"
        } else {
            "off"
        },
        qip_deepbrain::research::OPPORTUNITY_SENTINEL_VARIABLE
    );
    println!(
        "  research:         {}",
        if research_config.every_cycles == 0 {
            "disabled (QIP_DEEPBRAIN_RESEARCH_EVERY=0)".to_string()
        } else {
            format!(
                "every {} cycle(s) under jurisdiction {}; the compute market grants {} CPU and \
                 {} GPU unit(s) and {} QPU unit(s) a sweep by marginal value (a QPU unit only \
                 with its classical baseline); {} bp of information acquisitions a sweep in \
                 curiosity-rank order; capabilities paper and shadow only",
                research_config.every_cycles,
                research_config.jurisdiction,
                research_config.compute_per_sweep,
                research_config.compute_per_sweep,
                research_config.qpu_per_sweep,
                research_config.acquisition_budget_bp
            )
        }
    );
    // Reflex packages the Cognitive Compiler distils from promoted research
    // are published here only once signed. No signer is installed: ADR
    // 0110's KMS signer is a separate lane, and the in-tree alternative — an
    // HMAC under a seed-derived key — is the defect W1.4 exists to remove.
    // Until it lands every package is compiled, counted as `held_unsigned`,
    // and written nowhere.
    // The tools this process runs (R12-EXPAND-6059) are read from the
    // settings already parsed rather than listed: the classical solver
    // always, the quantum simulator where `compute` attached it, one
    // connector per catalogued source polled above.
    // The ontology registry the sweep consults, built here from the same
    // coverage map the detector reads: one Asset type per asset class the
    // universe holds, beside the types every detector reads. A class the
    // registry does not name stops the sweep by name.
    let research_ontology = qip_deepbrain::research::sweep_ontology_over(&research_coverage)?;
    let mut research = qip_deepbrain::research::ResearchLoop::new_for_node(
        research_config,
        research_coverage,
        &compute,
        config
            .connector_feed
            .as_ref()
            .map_or(&[][..], |feed| feed.source_ids.as_slice()),
    )?
    .with_ontology(research_ontology)?
    .with_package_store(
        config
            .storage
            .blobs(qip_deepbrain::research::REFLEX_PACKAGES_NAMESPACE)?,
    )
    .with_draft_store(
        config
            .storage
            .blobs(qip_deepbrain::research::REFLEX_PACKAGE_DRAFTS_NAMESPACE)?,
    );
    if let (Some(tally), qip_deepbrain::language::HostedDecision::Installed(hosted)) =
        (&language_model.replies, &language_model.hosted)
    {
        research = research.with_reply_tally(hosted.model.clone(), tally.clone());
    }
    println!(
        "  compiler:         promoted research is distilled into bounded reflex packages; no \
         package signer is installed (ADR 0535), so each is held unsigned and written as a \
         draft in its own store for the two-person model-pack publish to sign"
    );
    // The ambient journal (`ambient_journal.rs`): every sweep's signals and
    // attention events, on a hash-chained log as durable as the platform's.
    // A blank variable, an unopenable file or a broken chain stops the
    // process here rather than running a mesh whose attention nobody can
    // attribute afterwards.
    let ambient_destination = qip_deepbrain::ambient_journal::JournalDestination::resolve(
        std::env::var(qip_deepbrain::ambient_journal::AMBIENT_JOURNAL_VARIABLE).ok(),
        &config.event_log,
    )
    .map_err(configuration)?;
    let mut ambient = qip_deepbrain::ambient_journal::AmbientJournal::open(&ambient_destination)?;
    println!("  ambient journal:  {}", ambient_destination.describe());
    // The ambient mesh's door to the agency (`ambient_agency.rs`,
    // R12-AGENCY-7029): promotion, the action guard, then an append to an
    // internal outbox and nothing else. A broken outbox chain stops the
    // process here, as the journal's does.
    let outbox_destination = qip_deepbrain::ambient_agency::destination(
        std::env::var(qip_deepbrain::ambient_agency::AGENCY_OUTBOX_VARIABLE).ok(),
        &config.event_log,
    )
    .map_err(configuration)?;
    let mut agency = qip_deepbrain::ambient_agency::AmbientAgency::open(&outbox_destination)?;
    println!(
        "  agency outbox:    {} (drafts only; external action stays refused)",
        outbox_destination.describe()
    );
    // The research warehouse (`warehouse.rs`, R12-DATA-9054, ADR 0240):
    // resolved outcomes staged in Cloud Storage and batch-loaded into
    // BigQuery; nothing streams rows. Off, and printed as off, in every
    // environment that names no QIP_BIGQUERY_PROJECT and
    // QIP_BIGQUERY_DATASET; a half-named, unstaged or unreachable target
    // stops the process here rather than reading as a warehouse that is
    // quietly absent.
    let mut warehouse = qip_deepbrain::warehouse::OutcomeSink::from_lookup(
        &|name| std::env::var(name).ok(),
        clock.clone(),
    )
    .map_err(configuration)?;
    println!(
        "  warehouse:        {}",
        if warehouse.is_some() {
            format!(
                "resolved outcomes batch-loaded into {} from {}",
                qip_deepbrain::warehouse::OUTCOMES_TABLE,
                qip_deepbrain::warehouse::STAGING_PREFIX
            )
        } else {
            "off (QIP_BIGQUERY_PROJECT and QIP_BIGQUERY_DATASET unset)".to_string()
        }
    );
    // The remediation journal: the audit record of an automated action is
    // written here before the action runs, so a node that restarts after
    // disabling research still holds the account of why.
    let remediation_journal = qip_deepbrain::operations::RemediationJournal::beside(
        &config.event_log,
        std::sync::Arc::new(qip_core::SystemClock),
    )?;
    let mut operations =
        qip_deepbrain::operations::Operations::journalled(started, remediation_journal)?;
    // ADR 0156 5.6: signals attach to the deployment's own key when the
    // service, region and cell are configured, never to a literal two
    // deployments of this binary would share.
    operations = operations.with_configured_deployment(&|name| std::env::var(name).ok())?;
    println!(
        "  operations:       level shifts in iteration time open an incident; the one runbook \
         may switch off research until restart, and its audit record is journalled first"
    );
    println!(
        "  incidents:        each is journalled with its audit records and drafted, with a \
         replay fixture of its journal window, to the operations outbox; nothing is sent, and \
         scaling, rollback, restart or drain is left to a person (ADR 0213)"
    );

    // The tick desk (`tick_desk.rs`): the one reader of recorded market
    // history in a shipped binary. Off unless QIP_DEEPBRAIN_TICK_EVERY is
    // set; set, it refuses to start without an entitlement grant. It reads
    // the same lake namespace the outcome archive above writes the
    // platform's own records into, and writes its model cards and
    // opportunity maps under a namespace of its own.
    let tick_config =
        qip_deepbrain::tick_desk::TickDeskConfig::from_lookup(&|name| std::env::var(name).ok())
            .map_err(configuration)?;
    println!("  tick desk:        {}", tick_config.describe());
    let mut tick_desk = qip_deepbrain::tick_desk::TickDesk::new(
        tick_config,
        config.storage.blobs(qip_storage::lake::LAKE_NAMESPACE)?,
        config
            .storage
            .blobs(qip_deepbrain::tick_desk::OUTPUT_NAMESPACE)?,
    );

    // A restarted desk rescores its restored incumbents by the artifacts
    // their promotion records name (R12-MODEL-9003). One that cannot be
    // fetched is printed, and its incumbent blocks promotion by name.
    evolution = evolution.with_model_artifact_store(model_artifacts.clone());
    let (restored_artifacts, missing_artifacts) = evolution
        .restore_model_artifacts(&platform, |digest| {
            read_model_artifact(model_artifacts.as_ref(), digest)
        })?;
    println!(
        "  model artifacts:  {} restored from the promotion log, {} missing",
        restored_artifacts.len(),
        missing_artifacts.len()
    );
    for (reference, why) in &missing_artifacts {
        println!("    {reference}: {why}");
    }

    // The scout bucket's records (R12-DATA-8014, decision 33.101): the scout
    // job writes each research fetch there, and the deep brain may only read
    // that bucket. Named only where the vendor job runs; off where no
    // deployment names one. A named bucket must be reachable through the same
    // Google endpoint and credential the manifest registry uses.
    let scout_records =
        qip_deepbrain::scout_records::from_lookup(&|name| std::env::var(name).ok(), clock.clone())
            .map_err(configuration)?;
    if let Some(reader) = &scout_records {
        println!(
            "  scout records:   reading bucket {} ({}); every valid record's manifest is kept \
             through the manifest registry",
            reader.bucket(),
            qip_deepbrain::scout_records::BUCKET_VARIABLE
        );
    }

    // The research backlog (ADR 0214): while the AI platform is lost —
    // this node's own readiness reporting stalled, persistently failing,
    // halted or stopping — the search, learning, research and tick rounds
    // due on a cycle are held here instead of run, journaled in order beside
    // the event log, and drained when the node is ready again. Always
    // attached: a broken chain or a journal over its bound stops the process
    // here rather than running a gate with nowhere to queue.
    let backlog_destination =
        qip_deepbrain::cognition::BacklogDestination::beside(&config.event_log);
    let mut backlog = qip_deepbrain::cognition::ResearchBacklog::open(&backlog_destination)?;
    println!(
        "  research backlog: {} ({} held round(s) restored, capacity {})",
        backlog_destination.describe(),
        backlog.len(),
        backlog.capacity()
    );

    let run = node::run_with(
        &mut platform,
        &archive,
        &config,
        &status,
        &stop,
        &clock,
        inherited,
        Some(&mut evolution),
        node::Loops {
            research: Some(&mut research),
            operations: Some(&mut operations),
            tick: Some(&mut tick_desk),
            permissions: permission_watch.as_mut(),
            ambient: Some(&mut ambient),
            agency: Some(&mut agency),
            warehouse: warehouse.as_mut(),
            desk: Some(&mut desk_shipper),
            backlog: Some(&mut backlog),
            scout_records: scout_records.as_ref(),
        },
        |outcome| {
            println!();
            println!("{}", outcome.report.summarise());
            if let Some(round) = &outcome.evolution {
                println!("  {}", round.describe());
                // The champion/challenger contest, computed every round `turn`
                // runs and until now never printed: an operator watching the
                // cycle line saw candidates registered but never learned
                // whether any of them displaced the strategy that speaks for
                // an instrument, which is the question the succession desk
                // exists to answer.
                if let Some(challenge) = &round.challenge {
                    println!("  {}", challenge.describe());
                }
            }
            if let Some(round) = &outcome.learning {
                println!("  {}", round.describe());
                // The artifact, written under the digest the promotion
                // record names. A write that fails is printed and not
                // swallowed: the promotion stands in the log either way,
                // and an operator reading the cycle line must see that the
                // file a deployment would carry is not where the record
                // says it is.
                if let Some(published) = round.promotion.as_ref().and_then(|p| p.published()) {
                    match write_model_artifact(model_artifacts.as_ref(), published) {
                        Ok(()) => {
                            package_metrics
                                .count(names::MODEL_PACKAGES, labels([("outcome", "written")]));
                            println!(
                                "  model artifact written: {MODEL_ARTIFACTS_NAMESPACE}/{}",
                                published.file_name
                            );
                        }
                        Err(error) => {
                            package_metrics
                                .count(names::MODEL_PACKAGES, labels([("outcome", "failed")]));
                            println!(
                                "  model artifact NOT written ({}): {}",
                                published.file_name,
                                error.message()
                            );
                        }
                    }
                }
                // Named individually, not summed. An operator needs to know
                // *which* model has moved away from what it was fitted on, and
                // which feature carried it there.
                for observation in &round.drift {
                    if observation.above_threshold {
                        println!(
                            "    drift: {} is at {:.3} on {}, past its threshold",
                            observation.reference,
                            observation.population_stability_index,
                            observation.worst_feature
                        );
                    }
                }
                // The other direction of the same fact, and it is not the
                // same list. The lines above are per model against the sample
                // that model was fitted on; these are per model against a
                // feature the estimators say has moved further than their own
                // error can explain. An operator asked to re-evaluate three
                // models needs to know whether one feature carried all three,
                // because then there is one thing to look at and not three.
                for (reference, features) in &round.degraded {
                    println!(
                        "    degraded: {reference} reads {}, which drifted past the estimators' \
                         own bound",
                        features
                            .iter()
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
            }
            if !outcome.cognition.is_quiet() {
                println!("  {}", outcome.cognition.describe());
            }
            if let Some(round) = &outcome.tick {
                println!("  {}", round.describe());
            }
            if !outcome.tick_posteriors_without_subject.is_empty() {
                println!(
                    "  tick posteriors naming no subject: {} ({})",
                    outcome.tick_posteriors_without_subject.len(),
                    outcome.tick_posteriors_without_subject.join(", ")
                );
            }
            if let Some(round) = &outcome.research {
                println!("  {}", round.describe());
                if let Some(publisher) = ambient_tasks.as_mut() {
                    match publisher.publish_round(round, clock.now()) {
                        Ok(0) => {}
                        Ok(tasks) => println!(
                            "  ambient tasks:    {tasks} published to {}",
                            publisher.stream()
                        ),
                        Err(error) => {
                            eprintln!("  ambient tasks:    NOT published: {}", error.message())
                        }
                    }
                }
            }
            if let Some(round) = &outcome.agency {
                println!("  {}", round.describe());
            }
            if let Some(round) = &outcome.warehouse {
                println!("  {}", round.describe());
            }
            if let Some(line) = outcome.operations.as_ref().and_then(|o| o.describe()) {
                println!("  {line}");
            }
            for failure in &outcome.side_failures {
                println!("  not run: {failure}");
            }
            if let Some(round) = &outcome.source_alpha {
                println!("  {}", round.describe());
            }
            if let Some(findings) = &outcome.refetch {
                let unretrievable = findings
                    .iter()
                    .filter(|finding| {
                        finding.check
                            == Some(qip_data_finder::reference::RevisionCheck::Unretrievable)
                    })
                    .count();
                let revised = findings
                    .iter()
                    .filter(|finding| finding.check.as_ref().is_some_and(|c| c.is_revised()))
                    .count();
                println!(
                    "  re-fetch: {} extent(s) asked again, {revised} revised, {unretrievable} \
                     no longer served",
                    findings.len()
                );
            }
            if let Some(assessment) = &outcome.discovery {
                println!(
                    "  discovery: {} target(s) with no source, {} candidate(s) assessed, {} \
                     registered, {} catalogue problem(s)",
                    assessment.targets.len(),
                    assessment.decisions.len(),
                    assessment.registered(),
                    assessment.catalogue_problems.len()
                );
            }
            println!(
                "  {:>10} {:>4}  {}s against a {}s cadence{}",
                "elapsed",
                "",
                outcome.elapsed.as_secs_f64(),
                config.cycle_interval.as_secs_f64(),
                if outcome.overran_the_interval {
                    "  (over the cadence; the next cycle starts immediately)"
                } else {
                    ""
                }
            );
        },
    );
    // The error exit releases the connector arms' sessions too. Until
    // 2026-09-12 only the clean exit did, and the error exit is the one a
    // connector arm itself produces — a poll refused, a licence lapsed —
    // so the process that most needed to let go of a vendor's session was
    // the one that never did. The run's own error is what is reported; a
    // release that fails on top of it is appended rather than allowed to
    // replace it, because the first failure is the one an operator has to
    // diagnose. No flush on this path: the archive's hand-over is a clean
    // exit's, and a node that failed mid-cycle must not seal a log it did
    // not finish writing.
    let summary = match run {
        Ok(summary) => summary,
        Err(error) => {
            return Err(with_release(
                error,
                evolution.shutdown_connectors(clock.now()),
            ));
        }
    };

    println!();
    println!(
        "qip-deepbrain stopping: {}",
        summary.stopped_because.as_str()
    );
    println!(
        "  cycles:           {} ({} did not traverse every stage)",
        summary.cycles, summary.failed_cycles
    );
    println!(
        "  cadence:          {} cycle(s) ran past the {}s interval, longest {}s",
        summary.overruns,
        config.cycle_interval.as_secs_f64(),
        summary.longest_cycle.as_secs_f64()
    );
    println!(
        "  archived so far:  {} record(s) handed over between cycles",
        summary.archived_while_running
    );

    // A flush that fails releases the connector sessions too, on the same
    // terms as the run's error exit: the flush's own failure is reported
    // and a failed release appended. Until 2026-09-12 this was a `?`, so
    // the one exit between the run and the release skipped it.
    let flushed = match node::flush(
        &platform,
        &archive,
        config.storage.is_durable(),
        config.shutdown_budget,
        inherited,
    ) {
        Ok(flushed) => flushed,
        Err(error) => {
            return Err(with_release(
                error,
                evolution.shutdown_connectors(clock.now()),
            ));
        }
    };
    println!("  shutdown:         {}", flushed.describe());
    // The connector arms' sessions, released at an instant this root owns.
    // After the flush rather than before it, so a connector that cannot
    // stop cleanly does not leave the log unsealed; and not skipped, which
    // is what every exit did until 2026-09-12 — `ConnectorArm::shutdown`
    // had no caller.
    evolution.shutdown_connectors(clock.now())?;
    Ok(())
}

/// Prefix a start-up failure with the seam it came from, keeping its class.
///
/// `Error::invalid(format!("configuration: {}", error.message()))` was the
/// pattern, and it relabelled an `unavailable` open — the egress proxy not
/// listening, a deployment fact — as `invalid`, the class of a value that
/// is wrong, so an operator reading the code looked for a variable to fix
/// rather than a service to start.
fn configuration(error: Error) -> Error {
    relabel(&error, format!("configuration: {}", error.message()))
}

/// Two releases that must both run, folded into one `Result` that names
/// both failures rather than only the first.
///
/// `arm.shutdown(...).and(evolution.shutdown_connectors(...))` was the
/// pattern until 2026-09-12: `Result::and`'s argument is evaluated
/// regardless of `self`, so both releases did run, but `.and()` still
/// returns only `self`'s `Err` when `self` fails, discarding whatever
/// `evolution.shutdown_connectors` reported. An operator reading the exit
/// message after both a connector arm and the evolution's other connectors
/// failed to release saw one dead session named and had no way to know a
/// second was left open too. Mirrors [`relabel`]'s class-preserving rewrite:
/// the first failure's class is kept, its message gains the second's.
fn fold_releases(first: Result<()>, second: Result<()>) -> Result<()> {
    match (first, second) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(only), Ok(())) | (Ok(()), Err(only)) => Err(only),
        (Err(first), Err(second)) => Err(relabel(
            &first,
            format!(
                "{}; and a second connector session also failed to release: {}",
                first.message(),
                second.message()
            ),
        )),
    }
}

/// `error`, with a failed release of the connector sessions appended to it
/// and its class kept; `error` unchanged when the release succeeded.
///
/// The one shape every exit that leaves before the clean release uses —
/// the run's error, a failed flush, and a connector arm that could not be
/// opened or journaled after an earlier one was — so that the first
/// failure is always the one reported, because it is the one an operator
/// has to diagnose, and a release that fails on top of it is never allowed
/// to replace it.
fn with_release(error: Error, release: Result<()>) -> Error {
    match release {
        Ok(()) => error,
        Err(failure) => relabel(
            &error,
            format!(
                "{}; and releasing the connector sessions on the way out failed too: {}",
                error.message(),
                failure.message()
            ),
        ),
    }
}

/// `error` with `message` in place of its own, and its class kept.
///
/// The one place the class-preserving rewrite is written, so that its three
/// callers — the start-up prefix in [`configuration`], the double-failure
/// text in [`fold_releases`], and [`with_release`]'s appended release
/// failure — cannot drift into relabelling differently. This doc comment
/// said "two callers" and named only the first and the third until
/// 2026-09-13; a code review found `fold_releases` was already a third and
/// had been since it was added, which is exactly the drift a shared
/// function exists to prevent and a stale comment about it does not.
fn relabel(error: &Error, message: String) -> Error {
    match error {
        Error::Invalid(_) => Error::Invalid(message),
        Error::NotFound(_) => Error::NotFound(message),
        Error::Denied(_) => Error::Denied(message),
        Error::Numeric(_) => Error::Numeric(message),
        Error::Schema(_) => Error::Schema(message),
        Error::Io(_) => Error::Io(message),
        Error::Unavailable(_) => Error::Unavailable(message),
        Error::Guard(_) => Error::Guard(message),
        Error::Timeout(_) => Error::Timeout(message),
    }
}

/// The compute router's arms, read through `lookup` and applied to `base`.
///
/// The two variables are `QUANTUM_PROVIDER_VARIABLE` and
/// `QUANTUM_INSPIRED_VARIABLE` from `qip_kernel::compute_routing`, read by
/// `ComputeSettings::from_lookup` and by nothing else; the catalogue sets
/// them for this workload from `deepbrain_quantum_provider` and
/// `deepbrain_quantum_inspired`, non-null in dev and test only.
///
/// A function of its own, rather than two lines in `run`, so the test below
/// drives exactly the code the process runs: the settings this root reads,
/// applied to the configuration it builds the platform from. Before it, no
/// root set `quantum_enabled`, and the gateway, the dispatch gate and the
/// classical verification of a quantum candidate ran in no shipped binary.
fn with_compute_settings(
    lookup: &dyn Fn(&str) -> Option<String>,
    base: PlatformConfig,
) -> Result<(PlatformConfig, ComputeSettings)> {
    let compute = ComputeSettings::from_lookup(lookup)?;
    Ok((compute.apply(base), compute))
}

/// The operator's yield-shelf declaration, from the file `QIP_YIELD_SHELF_PATH`
/// names (ADR 0159 decision 4). Unset is the answer that routes nothing: there
/// is no default shelf. Set and unreadable or invalid stops the process — see
/// `qip_kernel::yield_shelf::load_file`.
fn load_yield_shelf() -> Result<Option<qip_kernel::yield_shelf::YieldShelfDeclaration>> {
    let Some(path) = std::env::var(qip_kernel::yield_shelf::PATH_VARIABLE)
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        return Ok(None);
    };
    qip_kernel::yield_shelf::load_file(&path).map(Some)
}

/// What this process will do, before it does any of it.
///
/// Everything an operator would otherwise have to infer from behaviour: which
/// guarantee was checked, what this node will not do, whether the run stops on
/// its own, where the evidence goes, and what a restart takes away.
/// The instrument universe, from the committed catalogue the deployment names.
///
/// Refused when unset. Every root used to assemble `Universe::new()`, so the
/// exposure buckets the kernel projects from the universe at assembly —
/// sector, country, asset class, venue — received nothing in any deployed
/// process and the two bucket limits in the default set could never fire;
/// an empty universe is the state that hid that, and a process that fell
/// back to one on a missing variable would hide it again. The catalogue's
/// hash is recorded in the `universe` namespace of the same storage the
/// event log archives to, under its hash and as `current`, so a run can say
/// which catalogue it sized against.
fn load_universe(
    storage: &StorageSettings,
    now: qip_core::Timestamp,
) -> Result<qip_financial::LoadedCatalogue> {
    let path = std::env::var("QIP_UNIVERSE_PATH")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            Error::invalid(
                "configuration: QIP_UNIVERSE_PATH is not set. Point it at the committed instrument \
                 catalogue — data/datasets/universe.json in the repository, mounted at \
                 /etc/qip/universe.json by the deployment; this process does not start on an \
                 empty universe, because an empty universe feeds no exposure bucket and \
                 nothing would say so",
            )
        })?;
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::io(format!(
            "configuration: QIP_UNIVERSE_PATH names {path}, which cannot be read: {error}"
        ))
    })?;
    let catalogue = qip_financial::catalogue::load(&text, now)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    qip_financial::catalogue::record_manifest(
        storage.key_value("universe")?.as_ref(),
        &catalogue.manifest,
    )?;
    Ok(catalogue)
}

/// Carry out the takedowns, corrections and opt-outs in the file
/// `QIP_SOURCE_REMOVALS_PATH` names, and say what was done.
///
/// Set and unreadable, or holding a request that does not check out, stops
/// the process: a publisher was told their content would come out, and a node
/// that started without doing it would go on reading them in silence.
fn apply_source_removals(
    platform: &mut qip_kernel::Platform,
    now: qip_core::Timestamp,
) -> Result<String> {
    let Some(path) = std::env::var(SOURCE_REMOVALS_PATH_VARIABLE)
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        return Ok(format!("none ({SOURCE_REMOVALS_PATH_VARIABLE} is not set)"));
    };
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::io(format!(
            "configuration: {SOURCE_REMOVALS_PATH_VARIABLE} names {path}, which cannot be read: \
             {error}"
        ))
    })?;
    platform.apply_source_removals(&text, now).map_err(|error| {
        Error::invalid(format!(
            "configuration: the source removals in {path} were not carried out: {}",
            error.message()
        ))
    })
}

/// The desk's limit set, from the file `QIP_RISK_LIMITS_PATH` names, and the
/// banner line that says which set this process runs under and its hash.
///
/// Unset, the shipped [`LimitSet::conservative_default`] — every deployment
/// today, and the only set any process has ever run under. Set, the file is
/// read once, here, validated against the shipped set through
/// [`LimitSet::from_document`], and never read again: it is the one path by
/// which a bound reaches a running process (ADR 0061), because a signed
/// recalibration produces a file for this variable to name and nothing on
/// the platform installs a set after boot. Set and unreadable, or readable
/// and invalid — not JSON, a bound that is not a positive number, a control
/// the shipped set carries and the file does not, or a shared-name limit
/// whose kind, axis, bucket, confidence, horizon or forced-reduction
/// differs from the shipped limit of that name — stops the process, the
/// posture `load_universe` takes: a desk that believed a loosening had been
/// deployed and was silently running the shipped set would find out from a
/// refusal, at the moment the gap costs something to have missed.
///
/// The hash is of the bytes read, so `sha256sum` on the committed file
/// answers the same string the banner prints; for the shipped set it is the
/// hash of the set as serialised, and the banner says which.
fn load_risk_limits() -> Result<(LimitSet, String)> {
    let Some(path) = std::env::var(RISK_LIMITS_PATH_VARIABLE)
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        let shipped = LimitSet::conservative_default();
        let serialised = serde_json::to_vec(&shipped)?;
        let banner = format!(
            "{} ({} limit(s)), the shipped set — {RISK_LIMITS_PATH_VARIABLE} is not set; \
             sha256 of the set as serialised {}",
            shipped.name,
            shipped.len(),
            qip_core::hash::sha256_hex(&serialised)
        );
        return Ok((shipped, banner));
    };
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::io(format!(
            "configuration: {RISK_LIMITS_PATH_VARIABLE} names {path}, which cannot be read: \
             {error}. Unset it to run the shipped set; a named file that does not read is not a \
             deployment on the shipped set"
        ))
    })?;
    let limits = parse_risk_limits(&text, &path)?;
    let banner = limits_banner(&limits, &path, text.as_bytes());
    Ok((limits, banner))
}

/// The parsing half of [`load_risk_limits`], split out so it is testable
/// without an environment variable or a file on disk — this workspace
/// forbids `unsafe`, and Rust 2024 made `std::env::set_var` unsafe, so a
/// test cannot set the variable this function's caller reads.
fn parse_risk_limits(text: &str, path: &str) -> Result<LimitSet> {
    LimitSet::from_document(text, path)
}

/// The banner half of [`load_risk_limits`], split out for the same reason as
/// [`parse_risk_limits`]: testable without an environment variable.
///
/// A file may loosen a bound without removing a control (ADR 0061 §7,
/// [`LimitSet::validate`]) — that loosening is the lane's whole purpose, not
/// a gap in it, so it belongs on the banner rather than in a refusal. Named
/// per changed limit, not merely "the file differs from shipped": an
/// operator reading the health output for what a deployment actually runs
/// needs the name a recalibration approval will also carry.
fn limits_banner(limits: &LimitSet, path: &str, text: &[u8]) -> String {
    let mut banner = format!(
        "{} ({} limit(s)) from {path}, sha256 {}",
        limits.name,
        limits.len(),
        qip_core::hash::sha256_hex(text)
    );
    for name in limits.bound_differences(&LimitSet::conservative_default()) {
        banner.push_str(&format!("\n  differs from shipped in: {name} bound"));
    }
    banner
}

/// The desk's §23.4 horizon policy — how the whole-book risk budget divides
/// across the four blueprint horizons, and which horizon each strategy sits
/// at — from the file `QIP_CENTRAL_HORIZONS_PATH` names.
///
/// `None` where the variable is unset or empty, which is every deployment
/// today (`grep -rn QIP_CENTRAL_HORIZONS_PATH infrastructure/environments` —
/// wired nowhere) and is `CentralPlane::arm_horizons`'s own honest answer for
/// no policy stated: it refuses to arm rather than arming an empty one. A
/// file that is present but cannot be read or does not parse as a
/// [`HorizonPolicy`] stops the process instead — the same posture
/// `load_universe` takes, because a desk that believed a policy was armed
/// and was silently running on none would find out from a cycle report, at
/// the moment the gap costs something to have missed, rather than at start-up.
fn load_central_horizons() -> Result<Option<HorizonPolicy>> {
    let path = std::env::var("QIP_CENTRAL_HORIZONS_PATH")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let Some(path) = path else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::io(format!(
            "configuration: QIP_CENTRAL_HORIZONS_PATH names {path}, which cannot be read: {error}"
        ))
    })?;
    parse_central_horizons(&text, &path).map(Some)
}

/// The parsing half of [`load_central_horizons`], split out so it is
/// testable without an environment variable or a file on disk — this
/// workspace forbids `unsafe`, and Rust 2024 made `std::env::set_var` unsafe,
/// so a test cannot set the variable this function's caller reads.
fn parse_central_horizons(text: &str, path: &str) -> Result<HorizonPolicy> {
    serde_json::from_str(text).map_err(|error| {
        Error::invalid(format!(
            "configuration: {path} does not hold a valid §23.4 horizon policy: {error}"
        ))
    })
}

/// The source-discovery candidate catalogue (§7.4-§7.6.2)
/// `QIP_DEEPBRAIN_SOURCE_CANDIDATES_PATH` names, or none where the variable
/// is unset or empty — every deployment today.
///
/// Candidates the finder has not yet assessed, not registered sources: the
/// crawl stage §7.4 asks for does not exist, so nothing in this workspace
/// discovers one on its own, and this file is an operator's list of hosts
/// worth asking about, each beside the reviewed egress route it is probed
/// through (ADR 0060). Absent, this changes nothing (an empty list, the same
/// as every deployment runs on today); present but malformed — including an
/// entry naming no route, an `https` route, or a discovery instant after
/// `now` — it stops the process rather than running discovery against half
/// the candidates. An empty catalogue is refused too, because it and a
/// catalogue nobody mounted produce the same silent run.
fn load_source_candidates(
    now: qip_core::Timestamp,
) -> Result<Vec<qip_data_finder::catalogue::CandidateEntry>> {
    let path = std::env::var("QIP_DEEPBRAIN_SOURCE_CANDIDATES_PATH")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::io(format!(
            "configuration: QIP_DEEPBRAIN_SOURCE_CANDIDATES_PATH names {path}, which cannot be \
             read: {error}"
        ))
    })?;
    parse_source_candidates(&text, &path, now)
}

/// The discovery entity profiles `QIP_DEEPBRAIN_DISCOVERY_PROFILES_PATH`
/// names (R12-DATA-2016), or none where the variable is unset or empty.
/// Present but unreadable or malformed stops the process, as an unreadable
/// candidate catalogue does: a pass that silently generated no queries would
/// read the same as a platform with nothing to look for.
fn load_discovery_profiles()
-> Result<std::collections::BTreeMap<String, qip_data_finder::discovery_targets::EntityProfile>> {
    let path = std::env::var("QIP_DEEPBRAIN_DISCOVERY_PROFILES_PATH")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let Some(path) = path else {
        return Ok(std::collections::BTreeMap::new());
    };
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::io(format!(
            "configuration: QIP_DEEPBRAIN_DISCOVERY_PROFILES_PATH names {path}, which cannot be \
             read: {error}"
        ))
    })?;
    qip_deepbrain::discovery::parse_profiles(&text).map_err(|error| {
        Error::invalid(format!(
            "configuration: {path} does not hold valid discovery profiles: {}",
            error.message()
        ))
    })
}

/// The parsing half of [`load_source_candidates`], split out for the same
/// reason [`parse_central_horizons`] is: no test here may set the
/// environment variable the caller reads.
fn parse_source_candidates(
    text: &str,
    path: &str,
    now: qip_core::Timestamp,
) -> Result<Vec<qip_data_finder::catalogue::CandidateEntry>> {
    qip_data_finder::catalogue::load(text, now)
        .map(|loaded| loaded.entries)
        .map_err(|error| {
            Error::invalid(format!(
                "configuration: {path} does not hold a valid source-candidate catalogue: {}",
                error.message()
            ))
        })
}

fn banner(
    provenance: qip_deepbrain::trust::KeyProvenance,
    config: &DeepBrainConfig,
    cleared: &roster::ClearedRoster,
    platform: &Platform,
    ceiling: &str,
    bound: std::net::SocketAddr,
    archive: &ChainArchive,
    inherited: u64,
    limits: &str,
    reflex_packages: Option<(&std::path::Path, usize)>,
) {
    println!("qip-deepbrain health on {bound}");
    println!("  autonomy ceiling: {ceiling}");
    println!("  envelope key:     {}", provenance.describe());
    println!("  risk limits:      {limits}");
    println!("  agents:           {}", platform.organisation().len());
    println!(
        "  live trading:     {}",
        if platform.is_live_capable() {
            "reachable"
        } else {
            "unreachable in this deployment"
        }
    );
    println!(
        "  hosting:          {} agent(s), of which {} may consult a language model",
        cleared.agents.len(),
        cleared.model_callers()
    );
    println!(
        "  not hosting:      {} — this node reaches no venue",
        cleared.excluded.join(", ")
    );
    println!(
        "  cycle:            one every {}s, no ceiling — a long cycle here is research, not a \
         fault",
        config.cycle_interval.as_secs_f64()
    );
    println!(
        "  run:              {}",
        match (config.max_cycles, config.max_runtime) {
            (Some(cycles), _) => format!("stops after {cycles} cycle(s)"),
            (None, Some(runtime)) => format!("stops after {}s", runtime.as_secs_f64()),
            (None, None) => "until quiesced on loopback".to_string(),
        }
    );
    println!("  event log:        {}", config.event_log.describe());
    if inherited > 0 {
        println!(
            "  continuing:       {inherited} record(s) read back from the log; this run's chain \
             carries on from there rather than starting again"
        );
    }
    for line in config.storage.banner_lines(
        &["the event log's hash chain, after every cycle and once on the way out"],
        &[
            "the world model, the opportunity queue and every agent's working state, which are \
             rebuilt from the chain and the universe",
            "the cycle in flight, if this process is killed rather than quiesced",
        ],
    ) {
        println!("{line}");
    }
    println!("  event chain:      {}", archive.describe());
    match reflex_packages {
        Some((dir, count)) => println!(
            "  reflex packages:  {count} verified at {} against the trust bundle's model-pack key; \
             none is handed to a cell",
            dir.display()
        ),
        None => println!(
            "  reflex packages:  none configured ({} unset); no published package is loaded",
            qip_deepbrain::reflex_consumer::PACKAGES_DIR_VARIABLE
        ),
    }
    if let Some(note) = config.durability_note() {
        println!("  note:             {note}");
    }
}

/// Apply the survival policy this process withholds under (R12-CAPITAL-4089)
/// and return the banner line.
///
/// Until this existed no composition root called
/// `Platform::set_survival_policy`, so every binary ran the kernel's library
/// default and the hedge tier of the survival waterfall withheld nothing in
/// any process that ever ran. Unset is the shipped figure, never zero; a
/// value that is not UTF-8, not a fraction, or below the shipped floor stops
/// the process with the variable named — see
/// `qip_kernel::survival::SurvivalPolicy::from_settings`.
fn apply_survival_policy(platform: &mut Platform) -> Result<String> {
    apply_survival_policy_from(platform, &|name| std::env::var(name))
}

/// [`apply_survival_policy`] over any lookup, so a test drives the root's own
/// install rather than calling the kernel beside it — a test that called
/// `set_survival_policy` itself passed with this function's call deleted.
fn apply_survival_policy_from(
    platform: &mut Platform,
    lookup: &dyn Fn(&str) -> std::result::Result<String, std::env::VarError>,
) -> Result<String> {
    let policy = survival_policy_from(lookup)?;
    platform.set_survival_policy(policy);
    Ok(policy.describe())
}

/// Read the desk mandate's risk tolerance into the platform's configuration
/// (ADR 0405), returning the start-up line that says which limits are in
/// force.
///
/// Unset is one: the operator's limit set exactly as written, which is what
/// this binary ran before the setting existed. A value that is present and is
/// not a fraction in `[0, 1]` stops the process with the variable named —
/// see `qip_kernel::limit_narrowing::desk_risk_tolerance_from_setting`. It is
/// never clamped, and never read as unset: a desk that believed it had
/// narrowed its limits would otherwise be running the full ceiling.
///
/// Over any lookup, so the refusals are testable without touching the
/// process environment. The kernel does not read this variable; it reads the
/// tolerance back from the mandate registry this configuration builds.
fn with_desk_risk_tolerance_from(
    config: PlatformConfig,
    lookup: &dyn Fn(&str) -> std::result::Result<String, std::env::VarError>,
) -> Result<(PlatformConfig, String)> {
    use qip_kernel::limit_narrowing::{
        DESK_RISK_TOLERANCE_VARIABLE, describe_desk_risk_tolerance,
        desk_risk_tolerance_from_setting,
    };
    let setting = match lookup(DESK_RISK_TOLERANCE_VARIABLE) {
        Ok(value) => Some(value),
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(_)) => {
            return Err(Error::invalid(format!(
                "configuration: {DESK_RISK_TOLERANCE_VARIABLE} is not valid UTF-8; write a \
                 fraction in [0, 1] such as 0.5, or unset it to run the operator's limits \
                 exactly as written — an unreadable tolerance is not a tolerance of one"
            )));
        }
    };
    let tolerance = desk_risk_tolerance_from_setting(setting.as_deref())?;
    Ok((
        config.with_desk_risk_tolerance(tolerance),
        describe_desk_risk_tolerance(tolerance, setting.is_some()),
    ))
}

/// The reading half of [`apply_survival_policy`], over any lookup, so the
/// refusals are testable without touching the process environment.
fn survival_policy_from(
    lookup: &dyn Fn(&str) -> std::result::Result<String, std::env::VarError>,
) -> Result<qip_kernel::survival::SurvivalPolicy> {
    let read = |name: &str| -> Result<Option<String>> {
        match lookup(name) {
            Ok(value) => Ok(Some(value)),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(Error::invalid(format!(
                "configuration: {name} is not valid UTF-8; set a decimal fraction or unset it \
                 for the shipped figure — an unreadable reserve is not a reserve of zero"
            ))),
        }
    };
    let hedge = read(qip_kernel::survival::HEDGE_CAPACITY_VARIABLE)?;
    let emergency = read(qip_kernel::survival::EMERGENCY_RESERVE_VARIABLE)?;
    qip_kernel::survival::SurvivalPolicy::from_settings(hedge.as_deref(), emergency.as_deref())
}

#[cfg(test)]
mod tests {
    //! `load_central_horizons` is the parser and the file read; this proves
    //! the field it fills actually changes what `Platform::arm_horizon_gate`
    //! does, not only that a document parses. Before this composition root
    //! read the variable, `grep -n with_central backend/crates/apps -r`
    //! found only `qip-api/tests/mesh.rs` — no production caller anywhere —
    //! so `CentralPlane::arm_horizons` refused to arm on every deployed
    //! cycle for want of a policy, which is the state `unconfigured` below
    //! reproduces as the premise the rest of the test contrasts against.

    // The workspace denies `panic_in_result_fn` for production code; in a
    // test the assertion is the deliverable and `?` keeps the setup readable.
    #![allow(clippy::panic_in_result_fn)]

    use super::*;
    use qip_core::Context;
    use qip_financial::universe::Universe;
    use qip_kernel::central::CentralConfig;
    use qip_risk::limits::LimitSet;

    #[test]
    fn a_malformed_limits_file_stops_the_process() {
        // Every refusal `parse_risk_limits` makes is a process that does not
        // start rather than one that falls back to the shipped set: a desk
        // that believed a loosening had been deployed and was silently
        // running the shipped set would find out from a refusal, not a
        // banner. JSON cannot spell NaN, so the not-a-number case is the
        // parser refusing the literal; the bound that is not a positive
        // number is the validator's.
        let shipped = LimitSet::conservative_default();
        // The admitting half, so the refusals below are choices: the shipped
        // set's own document loads, and a moved bound loads with the move.
        let text = serde_json::to_string(&shipped).expect("the shipped set serialises");
        assert_eq!(
            parse_risk_limits(&text, "limits.json").expect("the shipped document loads"),
            shipped
        );
        let moved = shipped
            .rebound("order-notional", 300_000.0)
            .expect("a known limit rebounds");
        let moved = parse_risk_limits(
            &serde_json::to_string(&moved).expect("serialises"),
            "moved.json",
        )
        .expect("a document that moves one bound loads");
        assert_ne!(moved, shipped, "the premise failed: nothing moved");

        for (label, document) in [
            ("not JSON", "{ this is not a limits file".to_string()),
            ("a NaN bound", text.replace("250000", "NaN")),
            (
                "a negative bound",
                text.replace("\"limit\":0.1", "\"limit\":-0.1"),
            ),
            (
                // A genuine addition, not a substitution: replacing
                // `"position-weight"` with `"order-notional"` also *removes*
                // `position-weight`, so this case used to be refused by the
                // coverage loop regardless of whether the duplicate check
                // itself ran — a mutation deleting that check would still
                // pass this case, which is the code review's own finding.
                "a duplicated name",
                serde_json::to_string(&LimitSet {
                    name: shipped.name.clone(),
                    limits: {
                        let mut limits = shipped.limits.clone();
                        limits.push(shipped.limits[0].clone());
                        limits
                    },
                })
                .expect("serialises"),
            ),
            (
                "a removed control",
                serde_json::to_string(&LimitSet {
                    name: shipped.name.clone(),
                    limits: shipped.limits[1..].to_vec(),
                })
                .expect("serialises"),
            ),
        ] {
            assert_ne!(
                document, text,
                "the premise failed: the {label} document is the shipped one"
            );
            let error = parse_risk_limits(&document, "limits.json")
                .expect_err(&format!("a limits file with {label} loaded"));
            assert!(
                error.message().starts_with("configuration: limits.json"),
                "the {label} refusal does not name the file: {}",
                error.message()
            );
        }
    }

    #[test]
    fn a_limits_file_that_only_widens_a_bound_boots_and_the_banner_names_which_one_moved() {
        // Security review HIGH-1: a file that keeps every shipped control but
        // moves a bound is exactly the loosening ADR 0061 §7 exists to allow,
        // and it used to boot with a banner that said only the set's name and
        // hash. `limits_banner` now names the moved limit.
        let shipped = LimitSet::conservative_default();
        let moved = shipped
            .rebound("order-notional", 300_000.0)
            .expect("a known limit rebounds");
        assert_ne!(
            moved
                .limits
                .iter()
                .find(|limit| limit.name == "order-notional")
                .map(|limit| limit.kind.bound()),
            shipped
                .limits
                .iter()
                .find(|limit| limit.name == "order-notional")
                .map(|limit| limit.kind.bound()),
            "premise failed: the bound did not move"
        );

        let banner = limits_banner(&moved, "moved.json", b"irrelevant to this assertion");
        assert!(
            banner.contains("differs from shipped in: order-notional bound"),
            "the banner does not name the moved bound: {banner}"
        );

        let unchanged_banner = limits_banner(&shipped, "shipped.json", b"irrelevant");
        assert!(
            !unchanged_banner.contains("differs from shipped"),
            "the banner claims a difference for a set that reloaded unchanged: {unchanged_banner}"
        );
    }

    fn start() -> qip_core::Timestamp {
        qip_core::Timestamp::from_secs(1_760_000_000)
    }

    fn platform_with(central: CentralConfig) -> Result<Platform> {
        let config = PlatformConfig::default().with_central(central);
        let (context, _clock) = Context::deterministic(start(), config.seed);
        Platform::new(
            config,
            context,
            Telemetry::silent(),
            Universe::new(),
            LimitSet::conservative_default(),
        )
    }

    #[test]
    fn a_document_load_central_horizons_would_parse_arms_the_pool_gate() -> Result<()> {
        let mut unconfigured = platform_with(CentralConfig::default())?;
        assert!(
            unconfigured.arm_horizon_gate(start())?.is_none(),
            "the premise failed: an unconfigured platform already had a horizon policy"
        );

        // The document `load_central_horizons` reads and parses, written as
        // an operator would write it rather than built through the Rust
        // type — one bucket holding the whole default budget, and one claim,
        // because a policy naming no strategy is refused separately (§23.4:
        // every promotion to a capital-holding rung needs a claim to check
        // against). Decimals as bare JSON integers, matching the shape
        // `Decimal`'s own `Deserialize` accepts and `refuse_inexact_numbers`
        // polices elsewhere in this same declaration family.
        let text = r#"{
            "available_inventory": 10000000,
            "deployable_capital": 0,
            "capital_not_reserved_for_calls": 0,
            "reserved_capital": 0,
            "claims": [
                { "strategy": "strat-test", "source": "test", "horizon": "hours_to_days" }
            ],
            "despite": null
        }"#;
        let parsed = parse_central_horizons(text, "test-fixture")
            .expect("the document this test wrote parses");

        let mut configured = platform_with(CentralConfig {
            horizons: Some(parsed),
            ..CentralConfig::default()
        })?;
        assert!(
            configured.arm_horizon_gate(start())?.is_some(),
            "a stated horizon policy did not arm the gate"
        );
        Ok(())
    }

    #[test]
    fn a_horizon_document_that_is_not_json_is_refused_by_name_rather_than_silently_leaving_the_gate_unarmed()
     {
        let error = parse_central_horizons("not json", "/etc/qip/horizons.json")
            .expect_err("malformed JSON parsed as a horizon policy");
        assert!(
            error.message().contains("/etc/qip/horizons.json"),
            "the refusal does not name the file that failed to parse: {}",
            error.message()
        );
        assert!(
            error.message().contains("§23.4"),
            "the refusal does not say what kind of document was expected: {}",
            error.message()
        );
    }

    /// A double release failure names both failures, not only the first.
    ///
    /// Until 2026-09-12 the release at the connector-journal failure arm was
    /// composed with `arm.shutdown(...).and(evolution.shutdown_connectors(...))`:
    /// `Result::and`'s argument is a value, so both releases still ran, but
    /// `.and()` discards the second failure whenever the first side is
    /// already an `Err`. An operator reading a double-failure exit saw one
    /// dead session named and had no way to know a second was left open.
    ///
    /// Mutated by reverting `fold_releases` to `first.and(second)` —
    /// confirmed the double-failure case then reports only `"arm failed"`
    /// and the assertion for `"evolution failed"` fails; restored.
    #[test]
    fn a_double_release_failure_names_both_failures() {
        let first = Err(Error::io("arm failed"));
        let second = Err(Error::io("evolution failed"));
        let folded = fold_releases(first, second).expect_err("two failed releases folded to Ok");
        assert!(
            folded.message().contains("arm failed"),
            "the folded release dropped the first failure: {}",
            folded.message()
        );
        assert!(
            folded.message().contains("evolution failed"),
            "the folded release dropped the second failure: {}",
            folded.message()
        );

        // A single failure on either side is reported as itself, not padded
        // with a claim that a second release also failed.
        let single = fold_releases(Err(Error::io("arm failed")), Ok(()))
            .expect_err("a single failed release folded to Ok");
        assert_eq!(single.message(), "arm failed");
        let single = fold_releases(Ok(()), Err(Error::io("evolution failed")))
            .expect_err("a single failed release folded to Ok");
        assert_eq!(single.message(), "evolution failed");

        fold_releases(Ok(()), Ok(())).expect("two successful releases must fold to Ok");
    }

    #[test]
    fn a_document_load_source_candidates_would_parse_reaches_assess_sources() -> Result<()> {
        use qip_contracts::governance::Usage;
        use qip_core::Currency;
        use qip_data_finder::coverage::{SourceCoverage, SourceRegion, UpdateFrequency};
        use qip_data_finder::endpoint::{AccessMechanism, AuthRequirement, SourceEndpoint};
        use qip_data_finder::legal::{LicensingPosture, SourceLicense};
        use qip_data_finder::quality::SourceCost;
        use qip_data_finder::source::{SourceCandidate, SourceIdentity};
        use qip_events::Topic;
        use qip_financial::asset_class::AssetClass;

        // Written through the Rust type and re-serialised, rather than typed
        // as a JSON literal, so this test cannot drift from `SourceCandidate`'s
        // own shape the way a hand-copied fixture could.
        let candidate = SourceCandidate::new(
            SourceIdentity::new("test-source", "test feed", "Example Data Ltd")?,
            SourceEndpoint::parse(
                "https://test-source.example/quotes",
                AccessMechanism::Rest {
                    auth: AuthRequirement::None,
                    incremental_parameter: None,
                    page_size: 100,
                },
            )?,
            SourceCoverage::new(
                [AssetClass::Equity],
                [SourceRegion::Europe],
                ["EU0001".to_string()],
                UpdateFrequency::Minutely,
            )?,
            LicensingPosture::declared(SourceLicense::new(
                "qip-discovery-test-terms",
                [Usage::Derive],
            )?),
            SourceCost::free(Currency::USD),
            SourceRegion::Europe,
            [Topic::MarketQuote],
            "test",
            start(),
        )?;
        let entry = qip_data_finder::catalogue::CandidateEntry {
            candidate,
            egress_route: "http://127.0.0.1:9105".to_string(),
        };
        let text = serde_json::to_string(&vec![entry]).expect("a candidate catalogue serialises");
        let parsed = parse_source_candidates(&text, "test-fixture", start())
            .expect("the document this test wrote parses");
        assert_eq!(
            parsed.len(),
            1,
            "one candidate went in; {} came out",
            parsed.len()
        );

        // The wiring claim: a parsed catalogue actually reaches
        // `Platform::assess_sources`, through `DiscoveryDesk`, on its own
        // cadence -- one decision comes back per candidate even though the
        // scripted probe answers nothing, because a refusal is a decision
        // about the candidate and not the absence of one. Scripted rather
        // than the desk's own `NetworkProbe`, which `discovery.rs` proves on
        // its own: this test is about the document, not the socket.
        let mut platform = platform_with(CentralConfig::default())?;
        let mut desk = qip_deepbrain::discovery::DiscoveryDesk::with_probe(
            qip_deepbrain::discovery::DiscoveryConfig {
                every_cycles: 1,
                eligible_jurisdictions: std::collections::BTreeSet::from(["US".to_string()]),
            },
            parsed,
            Box::new(qip_data_finder::probe::InMemoryProbe::new()),
        );
        let assessment = desk
            .maybe_run(&mut platform, 1, start())?
            .ok_or_else(|| Error::not_found("a pass on its own cadence produced nothing"))?;
        assert_eq!(assessment.decisions.len(), 1);
        Ok(())
    }

    #[test]
    fn a_source_candidate_document_that_is_not_json_is_refused_by_name() {
        let error = parse_source_candidates("not json", "/etc/qip/candidates.json", start())
            .expect_err("malformed JSON parsed as a candidate catalogue");
        assert!(
            error.message().contains("/etc/qip/candidates.json"),
            "the refusal does not name the file that failed to parse: {}",
            error.message()
        );
        assert!(
            error.message().contains("source-candidate"),
            "the refusal does not say what kind of document was expected: {}",
            error.message()
        );
    }

    use qip_kernel::compute_routing::{QUANTUM_INSPIRED_VARIABLE, QUANTUM_PROVIDER_VARIABLE};

    /// A discrete problem the default routing policy admits to the quantum
    /// arm: 23 names, one over the exhaustive limit so the baseline is a
    /// heuristic, and within the simulator's 24 qubits.
    fn eligible_problem() -> Result<qip_optimization_engine::PortfolioProblem> {
        let n = 23;
        let assets: Vec<String> = (0..n).map(|i| format!("obj-A{i}")).collect();
        let covariance: Vec<Vec<f64>> = (0..n)
            .map(|i| (0..n).map(|j| if i == j { 0.04 } else { 0.012 }).collect())
            .collect();
        Ok(
            qip_optimization_engine::PortfolioProblem::new(assets, covariance)?
                .with_objective(qip_optimization_engine::Objective::MeanVariance)
                .with_expected_returns((0..n).map(|i| 0.05 + 0.001 * i as f64).collect())
                .with_risk_aversion(5.0)
                .with_bounds(vec![0.0; n], vec![0.3; n])
                .fully_invested(1.0)
                .with_cardinality(4),
        )
    }

    fn platform_from(
        pairs: &[(&str, &str)],
    ) -> Result<(Platform, qip_kernel::compute_routing::ComputeSettings)> {
        let map: std::collections::BTreeMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let (config, settings) =
            with_compute_settings(&|name| map.get(name).cloned(), PlatformConfig::default())?;
        let (context, _clock) = Context::deterministic(start(), config.seed);
        let platform = Platform::new(
            config,
            context,
            Telemetry::silent(),
            Universe::new(),
            LimitSet::conservative_default(),
        )?;
        Ok((platform, settings))
    }

    /// R2.6 (R12-QUANT-4052, 7016, 7206, 1076): the settings this root reads
    /// attach the simulated provider to the very router the platform sizes
    /// through, and an eligible problem is dispatched through the
    /// asynchronous gateway — submitted, not waited on, with the classical
    /// baseline answering the cycle that asked. Unset, no gateway exists.
    ///
    /// Mutation: in `with_compute_settings`, return `(base, compute)` instead
    /// of `(compute.apply(base), compute)` — no gateway is attached and the
    /// `quantum_gateway()` assertion fires. In `ComputeSettings::apply`,
    /// delete `config = config.with_quantum();` — the same assertion fires.
    #[test]
    fn the_deep_brains_compute_settings_attach_the_simulator_and_dispatch_through_the_gateway()
    -> Result<()> {
        let (unset, settings) = platform_from(&[])?;
        assert!(
            unset.compute_router().quantum_gateway().is_none(),
            "premise: with nothing set the router is classical, as every deployment was"
        );
        assert!(settings.describe().contains("off"));

        let (platform, settings) = platform_from(&[
            (QUANTUM_PROVIDER_VARIABLE, "simulated"),
            (QUANTUM_INSPIRED_VARIABLE, "on"),
        ])?;
        let router = platform.compute_router();
        let gateway = router
            .quantum_gateway()
            .ok_or_else(|| Error::invalid("the simulated provider was not attached"))?;
        assert!(gateway.provider().capabilities().simulated);
        assert!(settings.describe().contains("simulated"));

        let problem = eligible_problem()?;
        let (eligible, note) = router.quantum_assessment(&problem);
        assert!(
            eligible,
            "premise: the default policy admits this problem: {note}"
        );

        let decision = router.solve(&problem)?;
        assert!(
            decision.quantum_dispatch.submitted.is_some(),
            "the gateway was not asked: {:?}",
            decision.quantum_dispatch
        );
        assert!(
            !decision.chosen.is_quantum(),
            "the cycle that asked adopted a quantum answer, so the call was inline"
        );
        assert_eq!(gateway.stats()?.submitted, 1);
        // ADR 0006: the classical baseline was solved first, and whatever
        // answered is no worse than it.
        assert!(
            !decision.runs[0].solver.is_quantum()
                && decision.runs[0].solver != qip_optimization_engine::Solver::QuantumInspired,
            "the first run is not the classical baseline"
        );
        assert!(decision.objective <= decision.classical_objective);
        // The quantum-inspired rung the same settings turned on ran beside
        // it, through the solver registry, from this root's configuration.
        assert!(
            decision
                .run_for(qip_optimization_engine::Solver::QuantumInspired)
                .is_some(),
            "the quantum-inspired rung the settings enabled did not run"
        );
        Ok(())
    }

    /// An unknown provider value stops the process with the configuration
    /// prefix `main` exits 78 on, rather than starting classical.
    ///
    /// Mutation: in `ComputeSettings::from_lookup`, make the `Some(other)`
    /// arm return `QuantumProviderChoice::Off` — the `expect_err` fires.
    #[test]
    fn an_unknown_quantum_provider_value_stops_the_deep_brain_rather_than_starting_classical() {
        let refusal = platform_from(&[(QUANTUM_PROVIDER_VARIABLE, "qpu")])
            .map(|_| ())
            .expect_err("an unknown provider value was accepted");
        assert!(
            refusal.message().starts_with("configuration:"),
            "{}",
            refusal.message()
        );
    }

    /// R12-CAPITAL-4089 at the composition root: an unset survival
    /// configuration runs the shipped reserves, not the library's zero; a
    /// figure below the shipped floor, or one that is not readable, stops the
    /// process; a raised one is admitted; and the policy the root reads is the
    /// one the platform it assembles withholds under.
    ///
    /// Mutations that make it fail: return `SurvivalPolicy::default()` for an
    /// unset variable in `survival_policy_from` (first assertion); map the
    /// `NotUnicode` arm to `Ok(None)` (the unreadable assertion); delete the
    /// `set_survival_policy` call's body in the kernel, or the call to it in
    /// `apply_survival_policy_from` (the last assertion). The second of those
    /// passed until the round-2 mutation pass: the test called the kernel
    /// itself instead of the root's install.
    #[test]
    fn an_unset_survival_configuration_withholds_the_shipped_reserves_and_a_lowered_one_stops_the_process()
     {
        use qip_kernel::survival::{HEDGE_CAPACITY_VARIABLE, SurvivalPolicy};
        let only_hedge = |value: &'static str| {
            move |name: &str| {
                if name == HEDGE_CAPACITY_VARIABLE {
                    Ok(value.to_string())
                } else {
                    Err(std::env::VarError::NotPresent)
                }
            }
        };
        let unset = super::survival_policy_from(&|_| Err(std::env::VarError::NotPresent))
            .expect("an unset configuration is the shipped policy");
        assert_eq!(unset, SurvivalPolicy::shipped());
        assert!(
            unset.hedge_capacity_fraction().is_positive(),
            "premise: the shipped policy withholds hedge capacity"
        );
        assert!(
            super::survival_policy_from(&only_hedge("0")).is_err(),
            "a hedge capacity below the shipped floor was admitted"
        );
        assert!(
            super::survival_policy_from(&only_hedge("five percent")).is_err(),
            "a hedge capacity that is not a number was admitted"
        );
        assert!(
            super::survival_policy_from(&|_| Err(std::env::VarError::NotUnicode(
                std::ffi::OsString::from("x")
            )))
            .is_err(),
            "an unreadable survival variable was read as unset"
        );
        let raised = super::survival_policy_from(&only_hedge("0.2"))
            .expect("raising a reserve is always admitted");
        assert!(raised.hedge_capacity_fraction() > unset.hedge_capacity_fraction());

        let config = qip_kernel::PlatformConfig::default();
        let (context, _clock) = qip_core::Context::deterministic(
            qip_core::Timestamp::from_secs(1_760_000_000),
            config.seed,
        );
        let mut platform = qip_kernel::Platform::new(
            config,
            context,
            qip_observability::Telemetry::silent(),
            qip_financial::universe::Universe::new(),
            qip_risk::limits::LimitSet::conservative_default(),
        )
        .expect("a platform assembles");
        assert_eq!(
            platform.survival_policy(),
            &SurvivalPolicy::default(),
            "premise: before the root applies it, the library default withholds nothing"
        );
        super::apply_survival_policy_from(&mut platform, &|_| Err(std::env::VarError::NotPresent))
            .expect("the root installs the shipped policy");
        assert_eq!(platform.survival_policy(), &unset);
    }
    /// The root's own reading of `QIP_DESK_RISK_TOLERANCE` (ADR 0405), driven
    /// through the function `main` calls rather than the kernel's parser
    /// beside it: a test of the parser alone passes with the root's call
    /// deleted. Mutations, each of which fired: return the configuration
    /// without the tolerance installed; read a non-UTF-8 variable as unset;
    /// swallow the parser's refusal to a tolerance of one.
    fn only_desk_tolerance(
        value: &'static str,
    ) -> impl Fn(&str) -> std::result::Result<String, std::env::VarError> {
        move |name: &str| {
            if name == qip_kernel::limit_narrowing::DESK_RISK_TOLERANCE_VARIABLE {
                Ok(value.to_string())
            } else {
                Err(std::env::VarError::NotPresent)
            }
        }
    }

    #[test]
    fn an_unset_desk_tolerance_runs_the_operators_limits_a_stated_one_narrows_and_an_unreadable_one_stops_the_process()
     {
        // Absent: one, and the line says nothing was narrowed.
        let (config, line) =
            super::with_desk_risk_tolerance_from(qip_kernel::PlatformConfig::default(), &|_| {
                Err(std::env::VarError::NotPresent)
            })
            .expect("an unset tolerance is the operator's limits");
        assert_eq!(config.desk_risk_tolerance, qip_core::Decimal::ONE);
        assert_eq!(config, qip_kernel::PlatformConfig::default());
        assert!(
            line.contains("unset") && line.contains("exactly as written"),
            "{line}"
        );

        // Stated: it reaches the configuration the platform is assembled from.
        let (config, line) = super::with_desk_risk_tolerance_from(
            qip_kernel::PlatformConfig::default(),
            &only_desk_tolerance("0.5"),
        )
        .expect("a fraction is a tolerance");
        assert_eq!(config.desk_risk_tolerance, qip_core::dec!("0.5"));
        assert!(line.contains("at 0.5 of its ceiling"), "{line}");

        // Unreadable: the process does not start. Never one, never clamped.
        for value in ["half", "", "50", "1.5", "-0.1"] {
            let Err(error) = super::with_desk_risk_tolerance_from(
                qip_kernel::PlatformConfig::default(),
                &only_desk_tolerance(value),
            ) else {
                panic!("a desk tolerance of {value:?} was admitted");
            };
            assert!(
                error
                    .message()
                    .contains(qip_kernel::limit_narrowing::DESK_RISK_TOLERANCE_VARIABLE)
                    && error.message().contains("write a fraction"),
                "{value:?}: {}",
                error.message()
            );
        }
        let Err(error) =
            super::with_desk_risk_tolerance_from(qip_kernel::PlatformConfig::default(), &|_| {
                Err(std::env::VarError::NotUnicode(std::ffi::OsString::from(
                    "x",
                )))
            })
        else {
            panic!("an unreadable desk tolerance was read as unset");
        };
        assert!(
            error.message().contains("not valid UTF-8"),
            "{}",
            error.message()
        );
    }
}
