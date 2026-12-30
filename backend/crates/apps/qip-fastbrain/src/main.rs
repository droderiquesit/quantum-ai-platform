//! The Fast Brain node.
//!
//! Market data, microstructure, real-time risk and execution: the path that
//! must answer in microseconds to milliseconds.
//!
//! The rule this node exists to enforce is that **nothing on the fast path
//! waits for a language model**. It is checked at start-up rather than assumed:
//! the node refuses to run if any agent it would host holds
//! `call_language_model` or has a budget permitting one. A fast path that
//! blocks on a model call is not a fast path, and discovering that under load
//! is expensive. That check is the first thing this binary does and everything
//! else happens behind it — the node validates, and only then runs.
//!
//! It also refuses to start without a store it can actually write to. The
//! configuration is resolved and proven before the listener is bound, because a
//! deployment that believed it was durable and was not passes every smoke test
//! it has and discovers the truth at the restart.
//!
//! # What it does once it is running
//!
//! Polls a feed, hands the platform what passed validation, runs a cycle, and
//! repeats on a clock. Each cycle is timed against the fast-path ceiling — the
//! same ceiling the roster check enforces — because a guarantee checked once at
//! start-up is a guarantee that drifts. A breach is counted and printed; a run
//! of them takes the node out of rotation without taking it down, which is the
//! honest response to a node that is alive and is not fast.
//!
//! # Stopping it
//!
//! `POST /quiesce` from the node itself, or a configured cycle or time bound.
//! Either way the loop finishes the cycle in flight, stops, and hands the event
//! log to the chain archive. There is no signal handler: this build has no
//! dependency that could install one, so a `SIGTERM` ends the process where it
//! stands and whatever has not reached the archive is lost. That is why the
//! archive also runs between cycles, and why a pre-stop hook should quiesce.

use qip_core::error::{Error, Result};
use qip_core::{Clock, SystemClock};
use qip_fastbrain::config::FastBrainConfig;
use qip_fastbrain::feed::Feed;
use qip_fastbrain::{health, node, roster};
use qip_kernel::evidence_removal::SOURCE_REMOVALS_PATH_VARIABLE;
use qip_kernel::{Platform, PlatformConfig};
use qip_market_ingestion::connector::journal::StreamJournal;
use qip_observability::Telemetry;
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
            eprintln!("qip-fastbrain: {}", error.message());
            std::process::exit(EX_CONFIG);
        }
        Err(error) => {
            eprintln!("qip-fastbrain: {}", error.message());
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

    let config = FastBrainConfig::from_env()?;
    config
        .storage
        .preflight()
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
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

    // The ceiling this deployment is permitted to run at. Read here for the
    // first time: `fastbrain.yaml` has always set QIP_AUTONOMY_CEILING from
    // the qip-config ConfigMap, and this binary has always ignored it and used
    // the shipped default. That failed safe — the default is paper trading —
    // but it meant an operator lowering the ceiling to `observation` in the
    // ConfigMap changed nothing here, which is a control that reads as present
    // and is not.
    //
    // `deployable` refuses the three live levels outright rather than lowering
    // them, so a ConfigMap edited past review stops this process instead of
    // starting it somewhere it should not be.
    //
    // Resolved before the feed rather than after it because the feed's
    // registration gate reads the registry this configuration stands for. The
    // order also refuses a live ceiling before any socket opens, which is the
    // right way round for the two to fail.
    let platform_config = PlatformConfig::default()
        .with_live_ceiling(AutonomyLevel::deployable(
            std::env::var("QIP_AUTONOMY_CEILING").ok().as_deref(),
        )?)
        // The committed counterfactual arms (R12-CAPITAL-4091, decision 17);
        // a declaration that does not load stops the process.
        .with_counterfactual_alternatives(
            qip_kernel::counterfactual_alternatives::CounterfactualAlternatives::committed()?,
        );
    // The desk mandate's risk tolerance (ADR 0405): unset is the operator's
    // limits exactly, and an unreadable value stops the process here, before
    // a platform is assembled on it.
    let (platform_config, tolerance_banner) =
        with_desk_risk_tolerance_from(platform_config, &|name| std::env::var(name))?;
    println!("  risk tolerance:   {tolerance_banner}");
    // The registry the connector is admitted against is the one the platform
    // will hold: `registration_registry` is the same function `Platform::new`
    // applies at assembly, so the feed cannot open a source on a record the
    // platform then does not have. This root commits no record yet, so the
    // registry is the shipped requirement table with nothing in it — and a
    // source needing an account is refused by name at start, rather than
    // opened on nobody's registration.
    let registrations = platform_config
        .registration_registry()
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;

    let mut feed = Feed::open(
        config.live_feed.as_ref(),
        config.connector_feed.as_ref(),
        config.replay_path.as_deref(),
        config.tape_path.as_deref(),
        &registrations,
        config.seed,
        config.cycle_interval,
        started,
    )
    .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // The stream's durable record, opened before the health listener is served
    // and on the same storage the event log archives to. Until this call every
    // restart began with an empty dedup window, so a table-shaped source — the
    // ECB reference rates serve their whole table on every poll — republished
    // all of it as new observations at each rollout, and the session and span
    // figures that turn "streamed for a week" into a checkable claim reset to
    // zero at every start-up.
    //
    // `StreamJournal::open` writes the ledger as it opens, so a store this
    // process cannot write to stops it here rather than at the first poll,
    // after the node has reported healthy. That ordering is the point: a
    // process that reported ready and then discovered its journal had nowhere
    // to go was streaming with no record for however long that took.
    //
    // A zero resume is normal and is logged, not refused: it is a first
    // session, or a checkpoint that genuinely carried nothing. What it means
    // for the next poll — everything the source re-serves is republished — is
    // said out loud, because that is the one case an operator would otherwise
    // read as the source having changed.
    let journal_banner = feed
        .journal_to(config.storage.key_value(StreamJournal::NAMESPACE)?)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?
        .map(|resumed| match resumed {
            0 => format!(
                "  stream journal:   on {}; nothing resumed, so this is a first session (or the \
                 last checkpoint carried nothing) and the next poll republishes whatever the \
                 source re-serves",
                StreamJournal::NAMESPACE
            ),
            resumed => format!(
                "  stream journal:   on {}; {resumed} fingerprint(s) resumed from the previous \
                 session, so a redelivery of them is absorbed rather than republished",
                StreamJournal::NAMESPACE
            ),
        });
    // A tape must end before the roster's authorisation does. See
    // `Feed::refuse_tape_beyond` for the run that showed why.
    if let Some(interval) = roster::shortest_review_interval(started) {
        feed.refuse_tape_beyond(interval)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    }
    // The clock the platform reasons on. A tape owns its own, and the
    // platform must be assembled on it: opportunities expire at tape time,
    // and a router asked for a latency budget measured from the wall clock
    // against a deadline in 2025 would refuse every panel as already late.
    // Everything operational — the health surface, the run bound, telemetry
    // timestamps — stays on the wall clock, which is what an operator is on.
    let platform_clock: Arc<dyn Clock> = match feed.owned_clock() {
        Some(tape_clock) => tape_clock,
        None => clock.clone(),
    };

    let context = qip_core::Context::new(platform_clock, platform_config.seed);
    let ceiling = platform_config.autonomy_ceiling.to_string();
    // The registry handle is taken before the telemetry moves into the
    // platform, because the health thread below serves a scrape from it and
    // must read the same one the cycle writes to. A registry constructed
    // separately for the health thread would answer every scrape empty forever
    // while the platform recorded into one nothing could reach — which is the
    // shape of the defect this whole surface exists to close, rebuilt one
    // level up.
    let telemetry = Telemetry::foreground("qip-fastbrain", clock.clone());
    let metrics = telemetry.metrics.clone();
    // A second handle on the same three `Arc`s, taken for the same reason the
    // registry handle above is: the drain thread must read the registry the
    // cycle writes to. A `Telemetry::new` of its own would export an empty
    // surface for ever while the platform recorded into one nothing could
    // reach — the defect the comment above describes, one level up again.
    let telemetry_for_export = telemetry.clone();
    // The universe this node sizes against, read and journaled before the
    // platform exists — see `load_universe` for why an unset path is a
    // refusal and not an empty universe.
    let catalogue = load_universe(&config.storage, started)?;
    // The limit set, read once here and never again: a bound reaches a
    // running process through this file and nothing else (ADR 0061).
    let (limits, limits_banner) = load_risk_limits()?;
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
    let platform = Platform::new(
        platform_config,
        context,
        telemetry,
        catalogue.universe,
        limits,
    )?;
    // The deep brain serves the strategic rows (ADR 0714 d3, R12-WORLD-9025).
    // The call consumes the platform and returns it inside the proof token;
    // without the binding there is no platform for the rest of this function.
    let mut platform = qip_fastbrain::node::assemble_lattice(platform);

    // The byte ceiling on the in-memory log, before the first cycle (owner
    // decision 3 of 2026-11-28, ADR 0748). On the committed `memory` store
    // the event log and the kernel journal held every record twice with no
    // bound by size, and the node outgrew its 2 GiB container in minutes —
    // hours before the first material release on its seed. On a durable
    // store the log is archived and nothing is released.
    if !config.storage.is_durable() {
        platform
            .bound_memory_log(qip_fastbrain::config::MEMORY_LOG_CEILING_BYTES)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
        println!(
            "  event log:        held in memory under {} MiB; past it the oldest records are \
             released as a whole range and the log replays from a checkpoint, not from genesis",
            qip_fastbrain::config::MEMORY_LOG_CEILING_BYTES / (1024 * 1024)
        );
    }

    // The survival policy, before anything is served (R12-CAPITAL-4089): the
    // hedge capacity and emergency reserve every construction withholds, and
    // the survival ceiling the Risk Gate reads re-derived under them at once.
    let survival_banner = apply_survival_policy(&mut platform)?;
    println!("  survival:         {survival_banner}");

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
        qip_core::secret::from_environment(qip_fastbrain::trust::ENVELOPE_KEY_VARIABLE)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // ADR 0110 decision 5: which deployment this is, named and never
    // inferred. Absent is refused, so a deployment that forgot to say what it
    // is cannot run on the seed-derived key the way a developer's machine may.
    // And `local` is refused where the platform's own markers show this is
    // deployed — Cloud Run's `K_*`, the GCE DMI name — so the one value that
    // relaxes the guards cannot be set by an environment edit on a revision.
    let deployment = qip_core::deployment::Deployment::parse_observed(
        std::env::var(qip_fastbrain::trust::DEPLOYMENT_VARIABLE)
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
    // R12-GOV-6121: a deployed process states the commit it was built from,
    // or it does not start — every decision it journals would otherwise name
    // code nobody can check out (`qip_kernel::decision_record`).
    qip_kernel::decision_record::require_source_commit(deployment)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let provenance =
        qip_fastbrain::trust::harden_central(&mut platform, envelope_key.as_deref(), deployment)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;

    // Where the desk's ledger records go. Built here, from the environment
    // read in this root and nowhere else, and before anything is served, so a
    // configured-but-invalid endpoint stops the process (exit 78) and an unset
    // one is announced in the banner below rather than discovered as a full
    // queue. `_certificate` is held for the life of `run`: dropping an issued
    // workload certificate stops its renewal.
    // The fast brain's desk ships on the `desk` chain, which it shipped on
    // first; qip-api and the deep brain each name their own.
    let (mut shipper, _certificate) = qip_fastbrain::ship::build(
        "qip-fastbrain",
        qip_fastbrain::ship::PRODUCER_ID,
        deployment,
        &clock,
        &|name| std::env::var(name).ok(),
    )?;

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
    // port below. Set means a thread starts that POSTs this node's metrics and
    // spans on an interval. Refused here, before the banner, so a deployment
    // that got the configuration wrong exits 78 rather than starting and
    // draining nowhere; and see `openobserve`'s module doc for why nothing
    // this process can reach answers on the other end today.
    let openobserve_config = qip_fastbrain::openobserve::from_env()?;
    // Bound rather than discarded: `DrainHandle::drop` stops the loop, so a
    // `_` pattern here would start the thread and stop it on the same line.
    // This binding must outlive `node::run` below.
    let _openobserve_drain = match &openobserve_config {
        Some(config) => Some(qip_fastbrain::openobserve::spawn(
            telemetry_for_export,
            config.clone(),
            clock.clone(),
        )?),
        None => None,
    };

    let status = Arc::new(Mutex::new(
        qip_fastbrain::status::NodeStatus::opening(
            &cleared,
            &config,
            feed.descriptor().name,
            feed.is_production_grade(),
            started,
        )
        .with_metrics(metrics),
    ));
    let stop = Arc::new(AtomicBool::new(false));

    banner(
        provenance,
        &config,
        &cleared,
        &feed,
        &platform,
        &ceiling,
        bound,
        &archive,
        &limits_banner,
    );
    // Read off the platform's own registry rather than the one handed to the
    // feed above. The two are built by the same function from the same
    // configuration, and printing the platform's is what would make a
    // disagreement between them visible instead of asserting there is none.
    for line in qip_fastbrain::feed::source_standings(platform.registrations())? {
        println!("{line}");
    }
    if let Some(line) = &journal_banner {
        println!("{line}");
    }
    // The standing gate, named so an operator can see it is consulted rather
    // than take the claim on trust: its check count rises once per poll and can
    // be held against the ledger's.
    if let Some(standing) = feed.licensing_standing() {
        println!("  licensing:        {standing}");
    }
    println!(
        "  universe:         {}; sector and country buckets are fed from it. Note ADR 0027: under the \
         conservative default the first desk order into an empty book is refused by \
         sector-concentration, and the decision is the risk desk's, not this process's",
        catalogue.manifest.describe()
    );
    println!("  {}", shipper.banner());
    match &openobserve_config {
        Some(config) => println!("  openobserve:      draining to {}", config.describe()),
        None => println!(
            "  openobserve:      not draining ({} is not set); telemetry stays local to \
             /metrics on the health port",
            qip_fastbrain::openobserve::URL_VARIABLE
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

    // One thread for the listener, blocking, no async runtime. It reads the
    // status the loop writes and never takes a lock the loop holds for longer
    // than an update, so it answers while a cycle is running — which is the
    // only way it can report a cycle that is stuck.
    {
        let status = status.clone();
        let stop = stop.clone();
        let clock = clock.clone();
        std::thread::Builder::new()
            .name("qip-fastbrain-health".to_string())
            .spawn(move || health::serve(&listener, &status, &stop, &clock))
            .map_err(|error| Error::io(format!("cannot start the health thread: {error}")))?;
    }

    let mut cycle_log = qip_fastbrain::cycle_log::CycleLog::new(qip_core::Duration::from_secs(10));
    let summary = node::run(
        &mut platform,
        &mut feed,
        &archive,
        &config,
        &status,
        &stop,
        &clock,
        &mut shipper,
        |outcome| {
            // A bounded line, not the cycle's report: stdout is Cloud Logging on
            // Cloud Run, and the event log and metrics already hold every cycle.
            if let Some(line) = cycle_log.observe(
                clock.now(),
                outcome.report.cycle,
                outcome.rejections.len(),
                outcome.over_budget,
                outcome.elapsed,
            ) {
                println!("{line}");
            }
        },
    )?;

    println!();
    println!(
        "qip-fastbrain stopping: {}",
        summary.stopped_because.as_str()
    );
    println!(
        "  cycles:           {} ({} record(s) observed, {} rejected)",
        summary.cycles, summary.observed, summary.rejected
    );
    println!(
        "  fast-path budget: {} breach(es), worst cycle {}us against a {}ms ceiling",
        summary.breaches,
        summary.worst_cycle.as_nanos() / 1_000,
        config.cycle_budget.as_millis()
    );
    println!(
        "  archived so far:  {} record(s) handed over between cycles{}",
        summary.archived_while_running,
        if config.storage.is_durable() {
            ""
        } else {
            " (none: the store is memory, which a restart empties)"
        }
    );
    println!(
        "  desk outcomes:    {} shipped to the ledger's stream, {} still pending ({})",
        summary.desk_outcomes_shipped,
        summary.desk_outcomes_pending,
        if shipper.is_shipping() {
            "pending records were not delivered and are lost with this process"
        } else {
            "not shipped: no fabric was configured"
        }
    );

    // The same rule as between cycles, for the same reason. With nothing
    // handed over while running, a flush into a memory store had the whole
    // log to seal: measured on the committed configuration, it spent the
    // entire shutdown budget (5,032 ms) sealing 9,472 records into a store
    // discarded a moment later, at the process's largest, and reported 8,034
    // left behind as though something had been lost.
    if !config.storage.is_durable() {
        println!(
            "  shutdown:         nothing flushed: the store is memory and keeps nothing past this \
             process, so the log's {} event record(s) end with it",
            platform.event_log().len()
        );
        return Ok(());
    }
    let flushed = node::flush(
        &platform,
        &archive,
        config.storage.is_durable(),
        config.shutdown_budget,
    )?;
    println!("  shutdown:         {}", flushed.describe());
    Ok(())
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
/// guarantee was checked, what the feed is and is not, whether the run stops on
/// its own, and what a restart takes away.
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

fn banner(
    provenance: qip_fastbrain::trust::KeyProvenance,
    config: &FastBrainConfig,
    cleared: &roster::ClearedRoster,
    feed: &Feed,
    platform: &Platform,
    ceiling: &str,
    bound: std::net::SocketAddr,
    archive: &ChainArchive,
    limits: &str,
) {
    println!("qip-fastbrain health on {bound}");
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
    for agent in &cleared.agents {
        println!(
            "  {}: {:?} budget, {} tool call(s), no language model",
            agent.id, agent.wall_time, agent.tool_calls
        );
    }
    println!("  every hosted agent is model-free and inside the fast-path budget");
    println!(
        "  cycle:            one every {}ms, ceiling {}ms, breach tolerance {}",
        config.cycle_interval.as_millis(),
        config.cycle_budget.as_millis(),
        config.breach_tolerance
    );
    println!(
        "  run:              {}",
        match (config.max_cycles, config.max_runtime) {
            (Some(cycles), _) => format!("stops after {cycles} cycle(s)"),
            (None, Some(runtime)) => format!("stops after {}s", runtime.as_secs_f64()),
            (None, None) => "until quiesced on loopback, or the feed runs out".to_string(),
        }
    );
    println!(
        "  feed:             {} ({})",
        feed.descriptor().name,
        if feed.is_production_grade() {
            "production-grade"
        } else {
            "NOT production-grade; no capital decision may rest on it"
        }
    );
    if let Some(requirement) = feed.production_requirement() {
        println!("  awaiting:         {requirement}");
    }
    if let Some(summary) = feed.tape_summary() {
        println!("  tape:             {summary}");
    }
    for line in config.storage.banner_lines(
        &["the event log's hash chain, between cycles and once on the way out"],
        &[
            "the market view, price history and feature state, which are rebuilt from the feed",
            "any cycle since the last hand-over, if this process is killed rather than quiesced",
        ],
    ) {
        println!("{line}");
    }
    println!("  event chain:      {}", archive.describe());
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
    //! `load_risk_limits` is the file read and `parse_risk_limits` the
    //! parser; this proves the parser refuses what a root must not boot on.

    use super::*;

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
