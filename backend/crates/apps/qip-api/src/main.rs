//! The API server.
//!
//! Reads its configuration from the environment, assembles a platform, and
//! serves. Every safety default is applied here and stated in the start-up
//! banner, so an operator can read what the process will and will not do
//! before it does anything.
//!
//! Credentials come from the environment, never from a file in the repository
//! and never from a default. A server with no credential configured refuses to
//! start: an API that would otherwise be unauthenticated is worse than one
//! that is down.
//!
//! Storage is read the same way and refused the same way. `QIP_STORAGE_TARGET`
//! and `QIP_STORAGE_ROOT` name the store, and a configuration that does not
//! describe one this process can write to stops the start-up rather than
//! falling back to memory — a deployment that believed it was durable and was
//! not would pass every smoke test it has and lose everything at the restart.

use qip_api::auth::{Authenticator, Credential, RateLimiter, Role};
use qip_api::cells::CellRegistry;
use qip_api::console::Console;
use qip_api::http::{Server, ServerLimits};
use qip_api::routes::Api;
use qip_api::web::{Router, Web};
use qip_core::error::{Error, Result};
use qip_core::time::Duration;
use qip_core::{Clock, SystemClock};
use qip_data_finder::registration::RegistrationRecord;
use qip_kernel::central::{ArbitragePolicy, CentralConfig, CentralPlane, PromotionEligibility};
use qip_kernel::compute_routing::ComputeSettings;
use qip_kernel::evidence_removal::SOURCE_REMOVALS_PATH_VARIABLE;
use qip_kernel::{Platform, PlatformConfig};
use qip_market_ingestion::connector::journal::StreamJournal;
use qip_observability::Telemetry;
use qip_risk::limits::{LimitSet, RISK_LIMITS_PATH_VARIABLE};
use qip_risk_engine::autonomy::AutonomyLevel;
use qip_storage::ChainArchive;
use qip_storage::settings::StorageSettings;
use std::sync::{Arc, Mutex};

/// Variables this binary used to read, with the refusal each now produces.
///
/// A retired variable has three possible fates and only one of them is safe.
/// Deleting the read leaves a deployment setting it silently ineffective —
/// the exact defect `manifest_wiring.rs` exists to catch, where an operator
/// "sees a diff, a new revision and no effect whatsoever". Accepting it and
/// mapping it onto something else guesses at intent. Refusing it by name, with
/// the replacement stated, is the third: the process stops, the message says
/// what to do, and `no_deployment_sets_a_variable_its_binary_refuses_to_start_with`
/// proves no deployment in the tree still sets either spelling.
///
/// Both messages are phrased "`<NAME>` is no longer read" deliberately. That
/// wording is what the acceptance walk reads a retired variable out of, so the
/// refusal and the test that no deployment trips it are the same fact written
/// once.
const RETIRED_CREDENTIAL_VARIABLES: [(&str, &str); 2] = [
    (
        "QIP_TOKEN_APPROVER",
        "configuration: QIP_TOKEN_APPROVER is no longer read. The approver role was removed \
         because no route required it, so the token it minted authorised nothing beyond what an \
         analyst token already grants. Unset this variable. Approving a venue registration is \
         POST /registrations/:source/approve and takes QIP_TOKEN_OPERATOR; approving a proposal \
         is not an API action at all and takes two kernel controls, risk and compliance.",
    ),
    (
        "QIP_TOKEN_APPROVER_FILE",
        "configuration: QIP_TOKEN_APPROVER_FILE is no longer read. The approver role was removed \
         because no route required it. Remove the token-approver secret mount from this \
         workload's catalogue entry and its rendered manifest: the Secret Manager container it \
         projects is no longer created, so the volume would fail to mount before this process \
         ever started. QIP_TOKEN_OPERATOR_FILE is the credential that approves a venue \
         registration.",
    ),
];

fn main() {
    if let Err(error) = run() {
        eprintln!("qip-api: {}", error.message());
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let now = clock.now();

    let address = std::env::var("QIP_API_ADDRESS").unwrap_or_else(|_| "127.0.0.1:8080".to_string());

    // The autonomy ceiling, read through the one constructor that refuses a
    // live one. This used to be `AutonomyLevel::parse`, which accepts all six
    // levels because the domain model has six — so `QIP_AUTONOMY_CEILING=
    // autonomous_live` started this process live-capable, and the only thing
    // standing between it and a real venue was that nobody had set it.
    //
    // Nothing is silently lowered: a live value is a refusal to start, not a
    // demotion to paper. An operator who configured live trading and got a
    // running paper process would believe something false about their
    // deployment, which is worse than a pod that will not start and says why.
    let ceiling = AutonomyLevel::deployable(std::env::var("QIP_AUTONOMY_CEILING").ok().as_deref())?;

    // The shapes this process streams, compared with the committed table
    // before storage is opened or a port bound (CICD-069). A body that changed
    // shape at a version consumers already trust stops the process here,
    // naming the topic and the bump to make. This was once built and
    // discarded, so start-up compared nothing and said it had.
    let schema_registry = qip_api::schema::verified_schema_registry()?;
    let schema_banner = qip_api::schema::banner(&schema_registry);

    // Resolved and proven writable before anything else is built. Failing here
    // costs a restart; failing at the first archived cycle costs the record of
    // everything that happened up to it. The environment is passed in rather
    // than read by the library: this is the composition root, the one place
    // that may read it, and the managed-target credentials it resolves go
    // through `qip_core::secret` so a deployment may mount them as files.
    let storage = StorageSettings::from_env(&|name| std::env::var(name).ok())
        .and_then(StorageSettings::require_authoritative)?;
    storage.preflight()?;
    // The same hand-over that archives the log seals the platform's own
    // orders, fills and verdicts into the Tick/Internal Lake (TICK-065).
    // Opened here, so a lake that cannot be opened stops the process rather
    // than the first archived cycle.
    let archive = Arc::new(
        ChainArchive::open(storage.key_value("event-log")?)?
            .with_outcome_lake(storage.blobs(qip_storage::lake::LAKE_NAMESPACE)?),
    );

    // The universe this process sizes against, read and journaled before the
    // platform exists — see `load_universe` for why an unset path is a
    // refusal and not an empty universe.
    let catalogue = load_universe(&storage, now)?;

    // The arbitrage desk's policy, read here because this is the one process
    // that ships the cycle whitelist down the mesh — see `load_arbitrage_policy`
    // for why an unset path is an empty whitelist and a set one that does not
    // read is a refusal. Set on the configuration before the platform exists,
    // so the plane `harden_central` rebuilds from that configuration carries
    // it too; a policy attached after the rebuild would be lost in the swap.
    let (arbitrage, arbitrage_banner) = load_arbitrage_policy()?;

    // ADR 0079's dark-region window, read here and in no other root — see
    // `load_region_dark_after` for why this is the root that owns it and why
    // unset is the derivation off rather than a default window. Set on the
    // configuration beside the arbitrage policy, before the platform exists,
    // for the same reason: the plane `harden_central` rebuilds from carries
    // it too.
    let (region_dark_after, region_dark_banner) = load_region_dark_after()?;

    // Who has registered with a venue, from the committed file the deployment
    // names — see `load_venue_registrations` for why an unset path is a
    // registry that records nobody and a named file that does not parse is a
    // refusal to start. Read before the configuration is built because the
    // registry the feed's admission gate consults is built from that
    // configuration a few lines below, and a record applied afterwards would
    // admit a source the connector had already been refused.
    let (venue_registrations, registrations_source) = load_venue_registrations()?;

    // Verify environment configuration signature if provided. Configuration
    // must come only from signed, reviewed sources to ensure environment
    // differences are visible and attributable (CICD-096).
    verify_config_signature()?;

    // The compute router's arms, read here as the deep brain reads them, so
    // the platform `POST /cycle` drives sizes through the same router shape.
    // Unset is the classical router; an unknown value stops the process.
    let compute = ComputeSettings::from_lookup(&|name| std::env::var(name).ok())?;
    let config = compute.apply(
        PlatformConfig::default()
            .with_live_ceiling(ceiling)
            .with_venue_registrations(venue_registrations)
            .with_desk_chain(qip_api::DESK_CHAIN)
            // The Hedge Brain searches the catalogue this process sizes
            // against; an empty list planned no hedge in any binary.
            .with_hedge_candidates(qip_kernel::config::paper_hedge_candidates(
                &catalogue.universe,
            ))
            // The committed counterfactual arms (R12-CAPITAL-4091, decision
            // 17); a declaration that does not load stops the process.
            .with_counterfactual_alternatives(
                qip_kernel::counterfactual_alternatives::CounterfactualAlternatives::committed()?,
            ),
    );
    // The desk mandate's risk tolerance (ADR 0405): unset is the operator's
    // limits exactly, and an unreadable value stops the process here, before
    // a platform is assembled on it.
    let (mut config, tolerance_banner) =
        with_desk_risk_tolerance_from(config, &|name| std::env::var(name))?;
    println!("  risk tolerance:   {tolerance_banner}");
    config.central.arbitrage = arbitrage;
    if let Some(shelf) = load_yield_shelf()? {
        config = config.with_yield_shelf(shelf);
    }
    config.central.region_dark_after = region_dark_after;
    // Operating permission at promotion (R12-GOV-6116, ADR 0155 section 22
    // as amended): the committed paper seed, baked into the image at
    // /etc/qip/eligibility/, armed for the venues and classes this catalogue
    // holds. Read from the repository only under QIP_DEPLOYMENT=local. A
    // seed that cannot be read, or is empty, stops the process with exit 78
    // rather than leaving every promotion unjudged.
    config.central.promotion_eligibility = match PromotionEligibility::load_seed(
        PromotionEligibility::seed_path(std::env::var("QIP_DEPLOYMENT").ok().as_deref()),
        &catalogue.universe,
    ) {
        Ok(armed) => Some(armed),
        Err(error) => {
            eprintln!("qip-api: {}", error.message());
            std::process::exit(78);
        }
    };

    // The source `POST /cycle` senses, chosen before the platform exists
    // because a tape owns the clock the platform must be assembled on. A
    // connector is admitted by the data finder's licensing catalogue inside
    // `ApiFeed::open`, before any socket is touched, and refused rather than
    // opened when its posture is not evaluated — see `feed.rs` for why the
    // absent case stays absent instead of falling back to generated prices.
    let feed_settings = qip_api::feed::FeedSettings::from_env()
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // The registration registry the connector is admitted against is the one
    // this configuration stands for — the same function the platform builds
    // its own from at assembly — so the feed cannot admit a source on a
    // record the platform then does not hold. With no registrations file
    // named the registry is the shipped table with no record, and every
    // source that needs an account is refused here until an operator approves
    // it through `POST /registrations/{source}/approve`, which reaches the
    // platform's registry and the event log but not a connector already
    // opened — a connector is admitted once, at start. A committed file is
    // how a deployment starts with those records already in place.
    let registrations = config
        .registration_registry()
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let mut feed =
        qip_api::feed::ApiFeed::open(&feed_settings, &registrations, config.seed, now)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // The stream's durable record, opened on the same storage the event log
    // archives to and before anything is served. Until this call every restart
    // began with an empty dedup window, so a table-shaped source — the ECB
    // reference rates serve their whole table on every poll — republished all
    // of it as new observations at each rollout, and the session and span
    // figures that turn "streamed for a week" into a checkable claim reset to
    // zero at every start-up.
    //
    // `StreamJournal::open` writes the ledger as it opens, so a store this
    // process cannot write to stops it here rather than at the first
    // `POST /cycle`, after the process has reported ready. A zero resume is a
    // first session, not a failure, and is said out loud because the next poll
    // then republishes whatever the source re-serves.
    let journal_banner = match feed.as_mut() {
        Some(feed) => feed
            .journal_to(storage.key_value(StreamJournal::NAMESPACE)?)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?
            .map(|resumed| match resumed {
                0 => format!(
                    "on {}; nothing resumed, so this is a first session (or the last checkpoint \
                     carried nothing) and the next poll republishes whatever the source re-serves",
                    StreamJournal::NAMESPACE
                ),
                resumed => format!(
                    "on {}; {resumed} fingerprint(s) resumed from the previous session, so a \
                     redelivery of them is absorbed rather than republished",
                    StreamJournal::NAMESPACE
                ),
            }),
        None => None,
    };
    // The clock the platform reasons on. A tape owns its own, and the
    // platform must be assembled on it: opportunities expire at tape time,
    // and a router asked for a latency budget measured from the wall clock
    // against a deadline in 2025 would refuse every panel as already late.
    // Everything operational — credentials, rate limits, the console's
    // staleness, telemetry timestamps — stays on the wall clock, which is
    // what an operator is on.
    let platform_clock: Arc<dyn Clock> = match feed.as_ref().and_then(|feed| feed.owned_clock()) {
        Some(tape_clock) => tape_clock,
        None => clock.clone(),
    };
    let context = qip_core::Context::new(platform_clock, config.seed);
    // Cloned before the platform takes it: `Telemetry` holds `Arc`s over its
    // registry, tracer and logger, so the clone shares the same underlying
    // state rather than starting a second, disconnected one. The OpenObserve
    // drain thread, if configured below, reads from this handle; the platform
    // records into the same one.
    let telemetry = Telemetry::foreground("qip-api", clock.clone());
    let telemetry_for_export = telemetry.clone();
    // The registry the request wrapper records the four golden signals into
    // (OBS-018), taken here for the same reason: it is the platform's own.
    let request_metrics = telemetry.metrics.clone();
    // The tracer for request-scoped spans (OBS-023), cloned before telemetry
    // is moved into the platform.
    let tracer = telemetry.tracer.clone();
    // The limit set, read once here and never again: a bound reaches a
    // running process through this file and nothing else (ADR 0061).
    let (limits, limits_banner) = load_risk_limits()?;
    // The model provider (ADR 0083 §4), handed in here rather than reached
    // for inside the kernel: the in-tree provider serves the four forms this
    // platform trains and nothing else. This process trains and promotes no
    // model — the deep brain does — so what it serves today is the
    // manifest it resumes from its own log, and a served score reaches no
    // filter here until a model of the kind §39.1 row 10 names exists.
    let mut platform = Platform::new_serving(
        config,
        context,
        telemetry,
        catalogue.universe,
        limits,
        Box::new(qip_training::serve::InTreeProvider),
    )?;

    // The trust root, before anything is served: install the operator's
    // envelope key when the deployment provides one, and refuse to run
    // live-capable on the seed-derived default. This process is the one that
    // dispatches envelopes down the mesh, so the key installed here is the
    // key every cell verifies those grants against. See `trust.rs` for why a
    // refusal and not a warning.
    //
    // Read through `qip_core::secret`, so the deployment may supply the key in
    // a file rather than in the process environment. That is what the Secret
    // Manager CSI driver projects into the pod, and a signing key in
    // `/proc/<pid>/environ` is one every child process and every crash dump
    // also has.
    let envelope_key = qip_core::secret::from_environment(qip_api::trust::ENVELOPE_KEY_VARIABLE)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // ADR 0110 decision 5: which deployment this is, named and never
    // inferred. Absent is refused, so a deployment that forgot to say what it
    // is cannot run on the seed-derived key the way a developer's machine may.
    // And `local` is refused where the platform's own markers show this is
    // deployed — Cloud Run's `K_*`, the GCE DMI name — so the one value that
    // relaxes the guards cannot be set by an environment edit on a revision.
    let deployment = qip_core::deployment::Deployment::parse_observed(
        std::env::var(qip_api::trust::DEPLOYMENT_VARIABLE)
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
    // The desk's fills, shipped to qip-ledgerd on this process's own chain
    // after every cycle `POST /cycle` runs. Unset QIP_FABRIC_URL: loud, and
    // bounded by the feed; see `qip_desk_ship::build`.
    let ship_clock: Arc<dyn qip_core::Clock> = clock.clone();
    let (desk_shipper, _desk_certificate) = qip_desk_ship::build(
        "qip-api",
        qip_api::DESK_CHAIN,
        deployment,
        &ship_clock,
        &|name| std::env::var(name).ok(),
    )?;
    println!("  {}", desk_shipper.banner());
    // The ledger's obligations, read before every cycle (R12-CAPITAL-4086).
    let ledger_obligations = qip_api::ledger_obligations::LedgerObligationsReader::from_lookup(
        &|name| std::env::var(name).ok(),
        deployment,
        clock.clone(),
    )?;
    println!("  {}", ledger_obligations.banner());
    qip_kernel::decision_record::require_source_commit(deployment)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let provenance =
        qip_api::trust::harden_central(&mut platform, envelope_key.as_deref(), deployment)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;

    // ADR 0110: the signer every policy payload, halt and capital envelope
    // leaves this process under. `kms` signs through Cloud KMS with keys that
    // never enter the process; `local` (a developer machine only) from a
    // keys file; unset keeps the shared key above for its last release. Each
    // asymmetric signer is proven against the trust bundle the cells hold
    // before anything is served, and the envelope signer is installed into
    // the plane here, after the operator key swap, so that swap cannot
    // discard it.
    let signing = qip_api::signing::configure(
        &qip_api::signing::SigningSettings::from_env(&|name| std::env::var(name).ok()),
        deployment,
        now,
        &|| {
            Arc::new(qip_api::signing::MetadataBearer(
                qip_storage::gcp::auth::MetadataServerTokens::new(clock.clone()),
            ))
        },
        clock.clone(),
    )
    .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    // ADR 0110 / REFLEX-9011: what the trained_models slot may name. Outside
    // a local deployment an absent release names nothing — see
    // `hold_models_to_release` for why that is the fail-closed reading.
    let release_banner = qip_api::signing::hold_models_to_release(
        &mut platform,
        deployment,
        std::env::var(qip_api::signing::MODEL_PACKS_VARIABLE)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .as_deref()
            .map(std::path::Path::new),
        std::env::var(qip_api::signing::TRUST_BUNDLE_VARIABLE)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .as_deref()
            .map(std::path::Path::new),
        now,
    )
    .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    if let qip_api::signing::SigningPosture::Asymmetric(signers) = &signing {
        // Through the platform's one-purpose seam, not `central_mut`: that
        // would hand this layer every mutator the central plane has.
        platform
            .install_envelope_signer(
                Arc::clone(&signers.envelope),
                Arc::clone(&signers.verifier) as Arc<dyn qip_contracts::trust::ArtefactVerifier>,
                now,
            )
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    }

    // The survival policy, before anything is served (R12-CAPITAL-4089): the
    // hedge capacity and emergency reserve every construction withholds, and
    // the survival ceiling the Risk Gate reads re-derived under them at once.
    let survival_banner = apply_survival_policy(&mut platform)?;
    println!("  survival:         {survival_banner}");

    // A tape must end before the roster's authorisation does, and the
    // assembled organisation is asked directly. See
    // `ApiFeed::refuse_tape_beyond_authorisation` for the run that showed why.
    if let Some(feed) = &feed {
        feed.refuse_tape_beyond_authorisation(&platform)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    }
    let feed_banner = feed.as_ref().map_or_else(
        || {
            format!(
                "none ({} and {} are not set); POST /cycle senses nothing and reasons over what \
                 the platform already holds, and no research route will show an instrument until \
                 a source is chosen",
                qip_api::feed::TAPE_PATH_VARIABLE,
                qip_api::feed::CONNECTOR_SOURCE_VARIABLE
            )
        },
        qip_api::feed::ApiFeed::describe,
    );
    // The standing gate, named so an operator can see it is consulted rather
    // than take the claim on trust: its check count rises once per admitted
    // cycle and can be held against the stream ledger's poll count.
    let licensing_banner = feed
        .as_ref()
        .and_then(qip_api::feed::ApiFeed::licensing_standing);
    let feed = feed.map(|feed| Arc::new(Mutex::new(feed)));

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
        .open_trial_book(storage.key_value("trial-book")?, "trial-book")
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;

    // The wallet statement, read and observed into the platform before
    // anything is served, on the wall clock — a statement is a document a
    // person dated. See `load_wallet_statement` for why unset is no feed and
    // set-but-unreadable is a refusal to start. Observed here rather than in
    // a route so that the very first cycle's LEARN stage reconciles it, and
    // wrapped around the router below so each admitted `POST /cycle`
    // re-reads a file that has changed.
    let (statement_feed, statement_banner) = load_wallet_statement(&mut platform, now)?;

    // The capital-fabric declaration, applied before anything is served, on
    // the same wall clock and for the same reason: a destination proposal is
    // an act a person dated. Until this existed, `decide_fabric`'s only
    // production caller passed `Wallet` commands, so §38.4's registry,
    // §37.1's corridor lifecycle and §37.3's seven-check gate were built and
    // reached by nothing, and `GET /transfer-gate` answered
    // `last_assessment: null` permanently rather than transiently. Applied
    // here rather than in a route so the first cycle sees the corridors the
    // desk declared, and wrapped around the router below so a corridor
    // appended while the process serves does not need a restart.
    let (fabric_feed, fabric_banner) = load_fabric_declaration(&mut platform, now)?;

    // The mesh backbone, where the deployment names cells to serve. Absent
    // configuration means the routes are absent: no listener binds, and the
    // banner says the deltas have nowhere to land here.
    let mesh_settings = qip_api::mesh::MeshSettings::from_env()?;
    let mesh = match &mesh_settings {
        Some(settings) => Some(Arc::new(Mutex::new(
            qip_api::mesh::MeshBackbone::open(
                settings,
                storage.key_value("mesh")?,
                clock.clone(),
                // The same trust root the plane signs envelopes with, so a cell
                // verifies policy and capital against one key and a rotation is
                // one secret rolled in one place. Absent here means policy
                // distribution is off and the backbone counts it, rather than
                // signing with something nobody verifies.
                envelope_key.as_ref().map(|key| key.as_bytes().to_vec()),
            )
            .map(|mut backbone| {
                // The shared key's removal date, re-checked at each dispatch
                // and not only by `signing::configure` above.
                backbone.bind_shared_key_to(deployment);
                // Under ADR 0110 the class keys replace the shared key for
                // payloads and halts as well as for envelopes.
                if let qip_api::signing::SigningPosture::Asymmetric(signers) = &signing {
                    backbone.sign_with(qip_api::mesh::PolicySigners {
                        policy: Arc::clone(&signers.policy),
                        halt: Arc::clone(&signers.halt),
                    });
                }
                backbone
            })?,
        ))),
        None => None,
    };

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
    // process's telemetry stays local, exactly as it always has. Set means a
    // thread starts that POSTs this process's metrics and spans on an
    // interval, and the handle must outlive `serve()` below — dropping it
    // would stop the thread while the process still runs.
    let openobserve_config = qip_api::openobserve::from_env()?;
    let _openobserve_drain = match &openobserve_config {
        Some(config) => Some(qip_api::openobserve::spawn(
            telemetry_for_export,
            config.clone(),
            clock.clone(),
        )?),
        None => None,
    };

    // A variable that used to mint a credential and now mints none.
    //
    // `QIP_TOKEN_APPROVER` produced a fifth bearer token, for a role no route
    // ever required — `required_role: Role::Approver` was zero rows of a table
    // in which the other four roles appeared 4, 38, 2 and 5 times. The role is
    // gone (see `qip_api::auth::Role` for why it was removed rather than given
    // a route), and with it the secret container and the mount in all four
    // environments.
    //
    // Ignoring the variable would be the quieter failure and the worse one: an
    // operator who had put a token behind it would believe a credential was
    // issued, and every rotation of it would change nothing. So it is refused
    // with the replacement named, the way `qip-edge-node` refuses
    // `QIP_MIRROR_PATH`. Both spellings, because `qip_core::secret` resolves a
    // mounted file through the `_FILE` variant and a deployment that mounted
    // the secret sets only that one — a refusal naming the bare variable alone
    // would miss every deployment that ever actually set it.
    for (variable, refusal) in RETIRED_CREDENTIAL_VARIABLES {
        if std::env::var(variable).is_ok_and(|value| !value.trim().is_empty()) {
            return Err(Error::invalid(refusal));
        }
    }

    // Credentials from the environment. Nothing is defaulted: an API that
    // starts unauthenticated because a variable was missing is worse than one
    // that does not start.
    let mut credentials = Vec::new();
    for (variable, role) in [
        ("QIP_TOKEN_MONITOR", Role::Monitor),
        ("QIP_TOKEN_VIEWER", Role::Viewer),
        ("QIP_TOKEN_ANALYST", Role::Analyst),
        ("QIP_TOKEN_OPERATOR", Role::Operator),
    ] {
        // Through `qip_core::secret`, so a deployment may mount the token as
        // a file. A refusal here is fatal rather than skipped: a token whose
        // file is named and unreadable must not become a role that quietly
        // does not exist, which would leave the API running with fewer
        // credentials than the operator configured and no indication of it.
        let Some(token) = qip_core::secret::from_environment(variable)? else {
            continue;
        };
        if token.len() < 32 {
            return Err(Error::invalid(format!(
                "{variable} is shorter than 32 characters; a token that can be guessed is not a credential"
            )));
        }
        credentials.push(Credential::from_token(
            format!("{}@env", role.as_str()),
            role,
            token,
            now,
            now.saturating_add(Duration::from_days(30)),
        ));
    }
    if credentials.is_empty() {
        return Err(Error::denied(
            "no credential is configured; set at least QIP_TOKEN_OPERATOR. An API that would otherwise be unauthenticated does not start.",
        ));
    }

    let platform = Arc::new(Mutex::new(platform));
    let authenticator = Arc::new(Authenticator::new(credentials));
    let rate_limiter = Arc::new(RateLimiter::new(Duration::from_secs(60), 600));

    // One registry, shared. The console reads staleness off it and `/regions`
    // serves the same observations, so a page and the JSON behind it cannot
    // disagree about which cells have gone quiet.
    let cells = Arc::new(CellRegistry::default());

    // Built before the API so the API can be handed the store the overview
    // page reads from. An API without it runs cycles the page never shows.
    let web = Arc::new(Web::new(
        platform.clone(),
        authenticator.clone(),
        rate_limiter.clone(),
        clock.clone(),
    ));
    let mut api = Api::new(
        platform.clone(),
        authenticator.clone(),
        rate_limiter.clone(),
        clock.clone(),
    )
    .with_cells(cells.clone())
    .with_archive(archive.clone())
    .with_cycle_overview(web.cycle_overview())
    .with_desk_shipper(desk_shipper)
    .with_ledger_obligations(ledger_obligations);
    if let Some(mesh) = &mesh {
        api = api.with_mesh(mesh.clone());
    }
    // ADR 0120: operator presence by WebAuthn assertion. All four settings or
    // none; a partial set stops the process (`PresenceSettings::assemble`).
    // With none, the capital-grant route refuses every caller, as it has
    // since ADR 0065 — and says so here rather than only at the route.
    let presence_settings = qip_api::presence::PresenceSettings {
        keys_dir: std::env::var(qip_api::presence::PRESENCE_VARIABLES[0]).ok(),
        challenge_key_hex: qip_core::secret::from_environment(
            qip_api::presence::PRESENCE_VARIABLES[1],
        )?,
        rp_id: std::env::var(qip_api::presence::PRESENCE_VARIABLES[2]).ok(),
        origin: std::env::var(qip_api::presence::PRESENCE_VARIABLES[3]).ok(),
    };
    match presence_settings
        .assemble()
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?
    {
        Some(presence) => {
            api = api.with_operator_presence(Arc::new(presence));
        }
        None => eprintln!(
            "qip-api: no operator is enrolled ({} unset); attested routes refuse every caller",
            qip_api::presence::PRESENCE_VARIABLES.join(", ")
        ),
    }
    // `with_feed` also admits the feed's source to the platform's reference
    // ledger — see its doc for why that lives there and not here.
    if let Some(feed) = &feed {
        api = api
            .with_feed(feed.clone())
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    }
    let api = Arc::new(api);
    let console = Arc::new(Console::new(
        platform.clone(),
        cells,
        authenticator.clone(),
        rate_limiter.clone(),
        clock.clone(),
    ));
    let router = Router::new(api, web).with_console(console);
    // With a statement feed, the router is wrapped so an admitted
    // `POST /cycle` re-reads the file before the API runs the cycle. Without
    // one the router is served bare: no code on the cycle path can re-read
    // anything, which is the structural form of "no feed".
    let handler: Arc<dyn qip_api::http::Handler> = match statement_feed {
        Some(feed) => Arc::new(qip_api::statement::StatementRefresh::new(
            router,
            Arc::new(Mutex::new(feed)),
            platform.clone(),
            authenticator.clone(),
            clock.clone(),
        )),
        None => Arc::new(router),
    };
    // Nested outside the statement wrapper, so an admitted cycle applies any
    // appended fabric command before the statement is re-read and before the
    // cycle runs. The order matters only in that both happen first; neither
    // reads what the other writes.
    let handler: Arc<dyn qip_api::http::Handler> = match fabric_feed {
        Some(feed) => Arc::new(qip_api::fabric::FabricRefresh::new(
            handler,
            Arc::new(Mutex::new(feed)),
            platform.clone(),
            authenticator.clone(),
            clock.clone(),
        )),
        None => handler,
    };

    // Outermost, so the latency it records is what the caller waited for the
    // whole chain to answer, and bound with the same limits it reports
    // saturation against (OBS-018).
    let server_limits = ServerLimits::default();
    let handler: Arc<dyn qip_api::http::Handler> = Arc::new(qip_api::golden::GoldenHandler::new(
        handler,
        request_metrics,
        server_limits.max_concurrent,
    )?);

    // Wrap with request tracing for OBS-023: create a span per request.
    let handler: Arc<dyn qip_api::http::Handler> =
        Arc::new(qip_api::TracingHandler::new(handler, tracer));

    let server = Server::bind(&address, handler, server_limits)?;
    let bound = server.local_address()?;

    // The start-up banner. An operator should be able to read what this
    // process will do before it does anything.
    println!("qip-api listening on {bound}");
    println!("  autonomy ceiling: {ceiling} ({})", ceiling.describe());
    println!(
        "  live trading:     {}",
        if ceiling.is_live() {
            "REACHABLE — requires two authenticated operators to enable"
        } else {
            "unreachable in this deployment"
        }
    );
    println!("  api version:      v1");
    println!("  event schemas:    {schema_banner}");
    println!(
        "  api surface:      {} route(s), described at {}",
        qip_api::ROUTES.len(),
        qip_api::routes::OPENAPI_PATH
    );
    // The live surface, in the same terms as the rest of the banner. An
    // operator reading it should know how long a stream stays open and what a
    // client is expected to do when it closes, before a dashboard is pointed
    // at this process and found to reconnect every five minutes.
    {
        let limits = qip_api::stream::StreamLimits::default();
        println!(
            "  live streams:     {} server-sent-event stream(s) under {}{}; heartbeat every {}s, \
             each connection closes after {}s and resumes on Last-Event-ID",
            qip_api::stream::StreamKind::ALL.len(),
            qip_api::routes::VERSION_PREFIX,
            qip_api::stream::STREAM_PREFIX,
            limits.heartbeat_after.as_secs(),
            limits.max_duration.as_secs()
        );
    }
    println!(
        "  operator ui:      {} surface(s) and {} console view(s), no JavaScript",
        qip_web::Surface::all().len(),
        qip_web::View::all().len()
    );
    println!(
        "  console:          read-only; it can trip the kill switch and has no path that \
         clears one"
    );
    println!("  deployment:       {deployment} (QIP_DEPLOYMENT)");
    println!("  capital trust:    {}", provenance.describe());
    println!("  artefact signing: {}", signing.describe());
    println!("  model release:    {release_banner}");
    println!("  risk limits:      {limits_banner}");
    println!("  feed:             {feed_banner}");
    if let Some(line) = &journal_banner {
        println!("  stream journal:   {line}");
    }
    if let Some(line) = &licensing_banner {
        println!("  licensing:        {line}");
    }
    if let Some(feed) = &feed {
        let Ok(feed) = feed.lock() else {
            return Err(Error::invalid(
                "the feed is in an inconsistent state before serving began",
            ));
        };
        if let Some(tape_clock) = feed.owned_clock() {
            println!(
                "  platform clock:   tape time, at {} until the first POST /cycle; credentials, \
                 rate limits and the console stay on the wall clock",
                tape_clock.now().to_rfc3339()
            );
        }
    }
    println!("  arbitrage desk:   {arbitrage_banner}");
    println!("  region darkness:  {region_dark_banner}");
    println!("  compute routing:  {}", compute.describe());
    println!("  wallet statement: {statement_banner}");
    println!("  capital fabric:   {fabric_banner}");
    match &mesh {
        Some(mesh) => {
            // The addresses come from the bound sockets rather than from the
            // configuration, so what the banner names is what is actually
            // listening — including a port the operating system chose.
            let Ok(mesh) = mesh.lock() else {
                return Err(Error::invalid(
                    "the mesh backbone is in an inconsistent state before serving began",
                ));
            };
            println!(
                "  mesh:             serving {} cell(s); deltas drain and capital dispatches \
                 on each POST /cycle",
                mesh.listeners()
                    .iter()
                    .filter(|listener| listener.role == "cells")
                    .count()
            );
            for listener in mesh.listeners() {
                match listener.role {
                    "cells" => println!(
                        "                    {} publishes deltas and polls capital at {} \
                         (its QIP_MESH_PEER)",
                        listener.cell, listener.address
                    ),
                    _ => println!(
                        "                    {} capital feed on loopback {} (internal)",
                        listener.cell, listener.address
                    ),
                }
            }
        }
        None => println!(
            "  mesh:             not served ({} is not set); cells pointed here are \
             partitioned and stop when their envelopes expire",
            qip_api::mesh::CELLS_VARIABLE
        ),
    }
    match &openobserve_config {
        Some(config) => println!("  openobserve:      draining to {}", config.describe()),
        None => println!(
            "  openobserve:      not draining ({} is not set); telemetry stays local to \
             this process",
            qip_api::openobserve::URL_VARIABLE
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
    for line in storage.banner_lines(
        &[
            "the event log's hash chain, at each completed cycle",
            "undelivered capital envelopes in the mesh spool, and their dead letters \
             (when the mesh is served)",
        ],
        &[
            "the in-memory event index and everything queried from it",
            "rate-limit counters",
            "which cells have reported and when",
            "the mesh delta inbox and its absorption counters",
        ],
    ) {
        println!("{line}");
    }
    println!("  event chain:      {}", archive.describe());
    {
        let platform = platform.lock().map_err(|_| {
            Error::invalid("the platform lock is poisoned before the first request")
        })?;
        println!("  registrations:    {registrations_source}");
        println!("  source standing:  {}", registrations_banner(&platform));
    }
    println!(
        "  universe:         {}; sector and country buckets are fed from it. Note ADR 0027: under the \
         conservative default the first desk order into an empty book is refused by \
         sector-concentration, and the decision is the risk desk's, not this process's",
        catalogue.manifest.describe()
    );

    server.serve()
}

/// One banner line: which catalogued sources stand registered, keyless or
/// pending, as the platform's own registry answers at start.
///
/// Read off the assembled platform rather than the configuration so the line
/// describes the registry a route will read, and every source in the
/// finder's catalogue is named so an operator sees what is refused as well
/// as what is admitted — a banner that listed only the admitted sources would
/// read as a platform with nothing to register.
fn registrations_banner(platform: &Platform) -> String {
    let catalogue = match qip_data_finder::admission::catalogue() {
        Ok(catalogue) => catalogue,
        Err(error) => return format!("the catalogue did not build: {}", error.message()),
    };
    let lines: Vec<String> = catalogue
        .iter()
        .map(|entry| {
            let standing = match platform.registration_standing(entry.source_id) {
                Ok(standing) => standing.describe(),
                Err(_) => "pending; refused until an operator approves it".to_string(),
            };
            format!("{} ({standing})", entry.source_id)
        })
        .collect();
    lines.join("; ")
}

/// CICD-096: refuse to start on a configuration whose signature does not
/// verify. Reads the values; `qip_api::config_signature::check` decides, so the
/// decision is testable. The key is read through `qip_core::secret`, so a
/// deployment mounts it as a file rather than placing it in the environment.
fn verify_config_signature() -> Result<()> {
    let signature = std::env::var("QIP_CONFIG_SIGNATURE").ok();
    if signature.as_deref().is_none_or(str::is_empty) {
        return Ok(());
    }
    let key = qip_core::secret::from_environment("QIP_CONFIG_SIGNATURE_KEY")?;
    qip_api::config_signature::check(std::env::vars(), signature.as_deref(), key.as_deref())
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

/// Where the venue registrations are read from: a JSON array of
/// `RegistrationRecord`s, mounted the way the universe is. Unset means nobody
/// has registered.
const VENUE_REGISTRATIONS_VARIABLE: &str = "QIP_VENUE_REGISTRATIONS_PATH";

/// The registrations the deployment commits, from the JSON file it names, and
/// the banner line that says where they came from.
///
/// `QIP_VENUE_REGISTRATIONS_PATH` unset is not a refusal: it is a deployment
/// where nobody has registered with a venue, and the platform's answer to that
/// is the fail-closed one — the shipped requirement table records nobody, and
/// every source needing an account is refused by name until an operator
/// approves it at runtime. Set and unreadable, or readable and not an array of
/// records, is a refusal to start: a process that fell back to "nobody
/// registered" because the file the operator pointed at was missing would run
/// healthy with every account-bearing source silently refused, and the
/// operator would look for the fault at the venue.
///
/// Nothing here can invent an attribution. `RegistrationRecord` has one
/// constructor, it refuses a blank operator, a blank terms citation and a
/// `secret` that is not a variable name, and the `Deserialize` impl goes
/// through that same constructor — so a malformed record is refused at load
/// with serde naming the field, and a pasted key is refused without being
/// echoed. That is the whole reason this reads records rather than accepting
/// a looser shape and validating it afterwards.
///
/// An empty array is refused too. A mounted file that registers nobody is a
/// configured feed that grants nothing, which reads to the next operator as a
/// registration that failed rather than as a deployment where nobody
/// registered; unsetting the variable says the second thing, and says it in
/// the plan as well as in the banner.
fn load_venue_registrations() -> Result<(Vec<RegistrationRecord>, String)> {
    let Some(path) = std::env::var(VENUE_REGISTRATIONS_VARIABLE)
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        return Ok((
            Vec::new(),
            format!(
                "none ({VENUE_REGISTRATIONS_VARIABLE} is not set); the registry records nobody \
                 and every source that needs an account stays refused until an operator \
                 approves it"
            ),
        ));
    };
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::io(format!(
            "configuration: {VENUE_REGISTRATIONS_VARIABLE} names {path}, which cannot be read: \
             {error}. Unset it to run with no registrations; a named file that does not read is \
             not a deployment where nobody registered"
        ))
    })?;
    let records: Vec<RegistrationRecord> = serde_json::from_str(&text).map_err(|error| {
        Error::invalid(format!(
            "configuration: {VENUE_REGISTRATIONS_VARIABLE} names {path}, which is not an array \
             of venue registrations: {error}. Each record carries source_id, operator, \
             terms_read_at, terms and secret.variable — the deployment variable the credential \
             is read under, never the credential; see docs/operations/registering-a-venue.md"
        ))
    })?;
    if records.is_empty() {
        return Err(Error::invalid(format!(
            "configuration: {VENUE_REGISTRATIONS_VARIABLE} names {path}, which registers nobody. \
             Unset the variable — the deployment then says out loud that nobody registered, \
             rather than mounting a file that grants nothing"
        )));
    }
    let banner = format!(
        "{} record(s) from {path}: {}",
        records.len(),
        records
            .iter()
            .map(|record| format!("{} by {}", record.source_id(), record.operator()))
            .collect::<Vec<_>>()
            .join("; ")
    );
    Ok((records, banner))
}

/// Where the arbitrage desk's policy is read from: a JSON `ArbitragePolicy`,
/// mounted the way the universe is. Unset means no desk.
const ARBITRAGE_POLICY_VARIABLE: &str = "QIP_ARBITRAGE_POLICY_PATH";

/// The arbitrage desk's policy, from the JSON file the deployment names, and
/// the banner line that says what was read.
///
/// `QIP_ARBITRAGE_POLICY_PATH` unset is not a refusal: it is the operator
/// saying there is no desk, and the platform's answer to that is the
/// fail-closed one — `CentralConfig::arbitrage` stays `None`, every cycle
/// whitelist ships empty, and each cell's installer declines by name. Set
/// and unreadable, or readable and not a policy, is a refusal to start: a
/// process that fell back to no desk because the file the operator pointed
/// at was missing would run healthy with the desk silently off, which is the
/// state that hid the empty universe once already. The content is only
/// parsed here; whether it says something the cell would refuse is judged
/// when the plane assembles, which also stops the process, naming the entry.
fn load_arbitrage_policy() -> Result<(Option<ArbitragePolicy>, String)> {
    let Some(path) = std::env::var(ARBITRAGE_POLICY_VARIABLE)
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        return Ok((
            None,
            format!(
                "none ({ARBITRAGE_POLICY_VARIABLE} is not set); every cycle whitelist ships \
                 empty and no cell installs a desk"
            ),
        ));
    };
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::io(format!(
            "configuration: {ARBITRAGE_POLICY_VARIABLE} names {path}, which cannot be read: \
             {error}. Unset it to run with no desk; a named policy that does not read is not \
             a desk that is off"
        ))
    })?;
    let policy: ArbitragePolicy = serde_json::from_str(&text).map_err(|error| {
        Error::invalid(format!(
            "configuration: {ARBITRAGE_POLICY_VARIABLE} names {path}, which is not an \
             arbitrage policy: {error}. See docs/operations/arbitrage-policy.md for the fields"
        ))
    })?;
    let banner = format!(
        "policy from {path}: strategy {}, {} market(s) across {} venue(s), funded in {}; \
         sized against that strategy's live grant at each cell",
        policy.strategy,
        policy.markets.len(),
        policy.venues.len(),
        policy.funding_instrument
    );
    Ok((Some(policy), banner))
}

/// Where the centre's dark-region window is read from (ADR 0079): a whole
/// number of seconds every cell of a region may be silent before the centre
/// derives the region dark. Unset means the derivation is off.
const REGION_DARK_AFTER_VARIABLE: &str = "QIP_REGION_DARK_AFTER";

/// ADR 0079's window, from the environment, and the banner line that says
/// what the process will and will not derive.
///
/// This is the root that owns the window, and the claim is checked rather
/// than assumed: `mesh.rs::pending_policy` is the one producer of the policy
/// payload — it runs `Platform::issue_region_shares`, which is where a dark
/// region's share bound is frozen — and `IngestSink::absorb` in the same
/// module is the one caller of `Platform::ingest_cell_report`, which is
/// where `last_heard` is written. Both are reached from `POST /cycle` in
/// `routes.rs` under the mesh lock. `qip-deepbrain` and `qip-fastbrain`
/// build no mesh and ingest no cell report, so a window stated there would
/// be a number over an empty `last_heard`: it could derive nothing, and a
/// banner saying "a region is dark after N seconds" on a process no cell
/// can reach would be a claim about a control that cannot fire. Neither
/// reads this variable, and `manifest_wiring.rs` refuses them a value.
///
/// Unset is not a refusal: it is the operator saying the derivation is off,
/// which `CentralConfig::region_dark_after` deliberately gives no default
/// for — there is no measurement in this tree to pick a window from, and a
/// default here would be a number nobody chose sitting where a region's
/// capital is decided. `/api/v1/regions` then answers
/// `"region_dark_after": null`, so a reader can tell "nobody is looking" from
/// "no region is dark". Set and not a whole number of seconds, zero, or
/// above the envelope ceiling is a refusal to start naming the variable: a
/// process that fell back to "off" because the operator mistyped the window
/// would run healthy with the control silently disarmed, which is the shape
/// the empty universe once had.
fn load_region_dark_after() -> Result<(Option<Duration>, String)> {
    let value = std::env::var(REGION_DARK_AFTER_VARIABLE).ok();
    let window = parse_region_dark_after(value.as_deref())?;
    let banner = match window {
        None => format!(
            "off ({REGION_DARK_AFTER_VARIABLE} is not set); no region is ever derived dark and \
             /api/v1/regions answers region_dark_after: null"
        ),
        Some(window) => format!(
            "a region is dark after {} second(s) of silence from every cell in it (ADR 0079); \
             nothing new enters a dark region and its last book is held",
            window.as_millis() / 1_000
        ),
    };
    Ok((window, banner))
}

/// The value of [`REGION_DARK_AFTER_VARIABLE`] as the duration the plane
/// reads, or `None` for unset or blank.
///
/// The parser refuses what only it can see — text that is not a whole
/// number of seconds. The two bounds, zero and the envelope ceiling, are the
/// plane's own and are refused once, in `CentralPlane::new`; they are
/// checked here by assembling a plane on the candidate configuration rather
/// than by restating the comparison, because a second copy of the bound at
/// this root would be a second claim about one fact, and the two would
/// drift. What this root adds is the variable's name in front of the
/// plane's message, so an operator reading the refusal is told which line
/// of the deployment to change rather than which field of a struct they
/// never see. The class of the refusal is the plane's (`relabelled` keeps
/// it), so an over-ceiling window is still `denied` and a zero one `invalid`.
fn parse_region_dark_after(value: Option<&str>) -> Result<Option<Duration>> {
    let Some(text) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    let seconds: i64 = text.parse().map_err(|error| {
        Error::invalid(format!(
            "configuration: {REGION_DARK_AFTER_VARIABLE} is {text:?}, which is not a whole \
             number of seconds: {error}. State the window as an integer such as 300, or unset \
             it to leave the derivation off"
        ))
    })?;
    let window = Duration::from_secs(seconds);
    // A validation-only assembly: the plane it builds is dropped on the next
    // line, and a reproducible key is used because no signature is ever made
    // with it. The literal is a sentence rather than key material — the
    // plane insists on thirty-two bytes, and the first version of this seam
    // handed it twenty-eight, so the admitting test below refused every
    // window and proved why an admitting half is not optional.
    CentralPlane::with_reproducible_key(
        b"validation only: this plane is dropped before it signs anything",
        CentralConfig {
            region_dark_after: Some(window),
            ..CentralConfig::default()
        },
    )
    .map_err(|error| {
        let message = format!(
            "configuration: {REGION_DARK_AFTER_VARIABLE} is {seconds}: {}",
            error.message()
        );
        error.relabelled(message)
    })?;
    Ok(Some(window))
}

/// The wallet statement the deployment names, observed into `platform`, and
/// the banner line that says what was read.
///
/// `QIP_WALLET_STATEMENT_PATH` unset is not a refusal: it is the operator
/// saying no custodian has reported to this process, and the platform's
/// answer is the honest one — nothing is observed, LEARN reconciles nothing,
/// and `/wallet` answers `assembled: false`. Set and unreadable, or readable
/// and not a statement, or dated in the future, or past the kernel's bound,
/// is a refusal to start naming the field: a process that fell back to no
/// feed because the file the operator pointed at was wrong would run
/// healthy with the wallet silently unobserved, which is the state every
/// deployment was in before this feed existed. Nothing is clamped — a
/// statement of 257 holdings is refused, not truncated to 256.
fn load_wallet_statement(
    platform: &mut Platform,
    now: qip_core::Timestamp,
) -> Result<(Option<qip_api::statement::StatementFeed>, String)> {
    let Some(feed) =
        qip_api::statement::StatementFeed::from_env(&|name| std::env::var(name).ok(), now)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?
    else {
        return Ok((None, qip_api::statement::absent_banner()));
    };
    feed.statement()
        .observe_into(platform)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let banner = feed.describe();
    Ok((Some(feed), banner))
}

/// The capital-fabric declaration the deployment names, applied into
/// `platform`, and the banner line that says what was read.
///
/// `QIP_CAPITAL_FABRIC_PATH` unset is not a refusal: it is the operator
/// saying no destination, corridor or transfer intent has been declared to
/// this process, and the platform's answer is the honest one — nothing is
/// journalled, the registry stays empty, and `/transfer-gate` answers
/// `last_assessment: null`. Set and unreadable, or readable and not a
/// declaration, or carrying a command the log refuses, is a refusal to start
/// naming the position: a process that fell back to no declaration because
/// the file the operator pointed at was wrong would serve with the fabric
/// silently unreached, which is the state every deployment was in before this
/// existed.
///
/// A command the *control* refuses is not a refusal to start. `decide_fabric`
/// answers a refused command with an `Outcome::Refused` inside an `Ok`
/// record, because the refusal is a decision and belongs on the chain — a
/// corridor proposed against a destination that was never verified is
/// evidence the desk should see, not a reason the API cannot serve.
fn load_fabric_declaration(
    platform: &mut Platform,
    now: qip_core::Timestamp,
) -> Result<(Option<qip_api::fabric::FabricFeed>, String)> {
    let Some(mut feed) = qip_api::fabric::FabricFeed::from_env(&|name| std::env::var(name).ok())
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?
    else {
        return Ok((None, qip_api::fabric::absent_banner()));
    };
    let applied = feed
        .apply_pending(platform, now)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let banner = format!("{} ({applied} applied)", feed.describe());
    Ok((Some(feed), banner))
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
    //! Two things this root pins. The operator page's example policy is one
    //! the plane accepts, so the page cannot drift from the type it
    //! documents — a runbook whose example is refused at start-up is worse
    //! than none. And what the committed catalogue does to the first desk
    //! order under the conservative default, which ADR 0027 has now decided:
    //! the two entries are `MaxAxisWeight` against equity rather than
    //! `MaxConcentration` against gross, so one position in an empty book is
    //! no longer the whole of its axis and the first order is admitted. The
    //! test asserts both halves, because a cap that admits everything is the
    //! `MaxExpectedShortfall` defect wearing the other mask.

    // The workspace denies `panic_in_result_fn` for production code; in a
    // test the assertion is the deliverable and `?` keeps the setup readable.
    #![allow(clippy::panic_in_result_fn)]

    use super::{limits_banner, parse_region_dark_after, parse_risk_limits};
    use qip_capital::MAXIMUM_ENVELOPE_VALIDITY;
    use qip_core::error::{Error, Result};
    use qip_core::{Context, Timestamp, dec};
    use qip_kernel::central::ArbitragePolicy;
    use qip_kernel::{Platform, PlatformConfig};
    use qip_observability::Telemetry;
    use qip_risk::AggregateFigures;
    use qip_risk::limits::LimitSet;

    // ADR 0079's window at this root. Each refusal is asserted to name the
    // variable as a delimited token, because the message an operator reads
    // at start-up has to point at the line of the deployment to change; the
    // plane's own message names a struct field they never see.
    fn names_the_variable(message: &str) -> bool {
        message
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|token| token == "QIP_REGION_DARK_AFTER")
    }

    #[test]
    fn an_unset_or_blank_dark_window_leaves_the_derivation_off() -> Result<()> {
        // Unset is the operator's "off", not a mistake: the field has no
        // default on purpose, and a root that invented one would arm the
        // derivation on a number nobody chose.
        assert_eq!(parse_region_dark_after(None)?, None);
        assert_eq!(parse_region_dark_after(Some(""))?, None);
        assert_eq!(parse_region_dark_after(Some("   "))?, None);
        Ok(())
    }

    #[test]
    fn a_dark_window_that_is_not_a_whole_number_of_seconds_stops_the_process_naming_the_variable() {
        // A mistyped window must not read as "off": the process would run
        // healthy with the control disarmed and nothing would say so.
        for text in ["five minutes", "1.5", "300s", "0x12c", "-"] {
            let error = parse_region_dark_after(Some(text))
                .err()
                .unwrap_or_else(|| panic!("{text:?} was admitted as a window"));
            assert!(
                names_the_variable(error.message()),
                "{text:?}: the refusal does not name the variable: {}",
                error.message()
            );
            assert!(
                error.message().contains("whole number of seconds"),
                "{text:?}: the refusal does not say what shape is wanted: {}",
                error.message()
            );
        }
    }

    #[test]
    fn a_zero_or_over_ceiling_dark_window_stops_the_process_naming_the_variable_and_the_ceiling() {
        // Both bounds are the plane's (`CentralPlane::new`); what this root
        // owes the operator is the variable's name in front of them.
        let zero = parse_region_dark_after(Some("0")).expect_err(
            "a zero window was admitted; every region would be dark between two reports",
        );
        assert!(names_the_variable(zero.message()), "{}", zero.message());
        assert!(
            zero.message().contains("no silence at all"),
            "the zero refusal is not the plane's own: {}",
            zero.message()
        );

        let negative =
            parse_region_dark_after(Some("-30")).expect_err("a negative window was admitted");
        assert!(
            names_the_variable(negative.message()),
            "{}",
            negative.message()
        );

        let past = MAXIMUM_ENVELOPE_VALIDITY.as_millis() / 1_000 + 1;
        let over = parse_region_dark_after(Some(&past.to_string()))
            .expect_err("a window past the envelope ceiling was admitted; it would notice a region only after every grant in it had expired");
        assert!(names_the_variable(over.message()), "{}", over.message());
        assert!(
            over.message().contains("ceiling"),
            "the over-ceiling refusal does not name the ceiling: {}",
            over.message()
        );
        assert_eq!(
            over.code(),
            "denied",
            "the plane refuses an over-ceiling window as denied and the root changed its class"
        );
    }

    #[test]
    fn a_dark_window_at_or_under_the_ceiling_is_the_duration_the_plane_reads() -> Result<()> {
        // The admitting half, without which the three refusals above could
        // be satisfied by a parser that refuses everything.
        assert_eq!(
            parse_region_dark_after(Some("300"))?,
            Some(qip_core::Duration::from_secs(300))
        );
        assert_eq!(
            parse_region_dark_after(Some(" 300 "))?,
            Some(qip_core::Duration::from_secs(300)),
            "surrounding whitespace is not part of a number"
        );
        // Exactly the ceiling is admitted: the plane refuses `>` and not `>=`,
        // and a root that refused the ceiling itself would disagree with it.
        assert_eq!(
            parse_region_dark_after(Some(
                &(MAXIMUM_ENVELOPE_VALIDITY.as_millis() / 1_000).to_string()
            ))?,
            Some(MAXIMUM_ENVELOPE_VALIDITY)
        );
        Ok(())
    }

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
        // hash — a reviewer reading the health output could not tell the
        // running set apart from the shipped one without hashing the file
        // themselves. `limits_banner` now names the moved limit.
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

    #[test]
    fn the_operator_pages_example_policy_is_one_the_plane_accepts() -> Result<()> {
        let page = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../docs/archive/operations/arbitrage-policy.md"
        ))
        .expect("the operator page is readable");
        let (_, rest) = page
            .split_once("```json\n")
            .ok_or_else(|| Error::not_found("the page's JSON example"))?;
        let (example, _) = rest
            .split_once("```")
            .ok_or_else(|| Error::not_found("the end of the page's JSON example"))?;
        let policy: ArbitragePolicy = serde_json::from_str(example)?;
        // Premise: the example says something, so acceptance below is of a
        // policy and not of an empty object.
        assert_eq!(policy.markets.len(), 1);
        policy.validate()?;
        let mut config = PlatformConfig::default();
        config.central.arbitrage = Some(policy);
        let (context, _clock) =
            Context::deterministic(Timestamp::from_secs(1_760_000_000), config.seed);
        Platform::new(
            config,
            context,
            Telemetry::silent(),
            qip_financial::universe::Universe::new(),
            LimitSet::conservative_default(),
        )?;
        Ok(())
    }

    const COMMITTED: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../../data/datasets/universe.json"
    );

    #[test]
    fn the_first_order_into_a_catalogued_universe_is_admitted_and_a_sector_past_the_cap_is_still_refused()
    -> Result<()> {
        let now = Timestamp::from_civil(2026, 9, 2);
        let text = std::fs::read_to_string(COMMITTED).expect("the committed catalogue is readable");
        let catalogue = qip_financial::catalogue::load(&text, now)?;
        // Premise: the universe is not empty, and the instrument the order
        // is about carries a sector — the axis the refusal names.
        let first = catalogue
            .universe
            .iter()
            .find(|object| object.is_decision_grade())
            .expect("the committed catalogue carries a decision-grade instrument")
            .clone();
        assert!(!catalogue.universe.is_empty());
        assert_ne!(
            first.sector,
            qip_financial::asset_class::Sector::Unclassified,
            "the fixture instrument has no sector to be concentrated in"
        );

        let config = PlatformConfig::default();
        let (context, _clock) = Context::deterministic(now, config.seed);
        let mut platform = Platform::new(
            config,
            context,
            Telemetry::silent(),
            catalogue.universe,
            LimitSet::conservative_default(),
        )?;
        // The book trades below, so it first holds the two returns the shipped
        // tail limits need: three real cycles, each recording the book's own
        // equity (R12-RISK-4095, owner decision 33.286). A book with fewer is
        // refused as unmeasured, which is the control working, not the sector
        // cap this test is about. The premises below still hold the book empty.
        for _ in 0..3 {
            platform.run_cycle(now);
        }
        // Premise: the kernel projected the sector axis for this instrument,
        // and the book is empty, so the order below is the first position.
        let axes = platform.exposure_axes_for(first.object_id.as_str());
        assert_eq!(
            axes.get("sector").map(String::as_str),
            Some(
                serde_json::to_value(first.sector)?
                    .as_str()
                    .expect("sector is a string")
            ),
            "the kernel did not project the sector bucket from the catalogue"
        );
        assert!(platform.risk_figures().gross_exposure().is_zero());
        assert_eq!(platform.risk_figures().fills(), 0);

        // The side is read from its wire form because this root deliberately
        // does not link the execution engine — `api_boundary.rs` holds it to
        // that — and `Side` is nameable nowhere else.
        let side = serde_json::from_str("\"buy\"")?;
        let order = platform.order_from(
            first.object_id.clone(),
            side,
            dec!("10"),
            first.price,
            "prop-adr-0027",
            vec!["hyp-adr-0027".to_string()],
            now,
        );
        platform.submit_order(order, now).map_err(|error| {
            Error::invalid(format!(
                "the first order into a catalogued universe was refused: {}. ADR 0027 replaced \
                 the share-of-gross denominator precisely so that one position in an empty book \
                 is no longer the whole of its axis",
                error.message()
            ))
        })?;

        // Half the test. Admitting the first order is only an improvement if
        // the control that replaced the old one can still veto, and the
        // failure this second half prevents is the one ADR 0027 is a reaction
        // to: `MaxExpectedShortfall` shipped in every default set and could
        // never fire, and a cap that admits everything is that defect wearing
        // the other mask. So the same axis is driven past 0.35 of equity and
        // must be refused by name.
        let equity = platform.risk_figures().equity();
        // Whole lots of the catalogue's default lot of one: the central
        // feasibility gate now sits ahead of every other control and refuses
        // a fractional size by name, so an off-grid order would prove the
        // wrong veto. The premise of this half is the sector cap, and half
        // the book's equity floored to a whole share is still past it.
        let breaching_quantity =
            ((equity * dec!("0.5")) / first.price).floor_to_step(qip_core::Decimal::ONE);
        assert!(
            breaching_quantity.is_positive(),
            "the premise: half the equity buys at least one whole share"
        );
        let breach = platform.order_from(
            first.object_id.clone(),
            side,
            breaching_quantity,
            first.price,
            "prop-adr-0027",
            vec!["hyp-adr-0027".to_string()],
            now,
        );
        let refusal = match platform.submit_order(breach, now) {
            Ok(()) => panic!(
                "half of this book's equity in one sector was admitted under a 0.35 axis-weight \
                 cap; the control ADR 0027 installed cannot fire"
            ),
            Err(error) => error.message().to_string(),
        };
        // The delimited token, not a substring: the refusal names the limit
        // as `sector-concentration: …`, and a message that merely mentioned
        // the word would not prove which control fired.
        assert!(
            refusal
                .split_whitespace()
                .any(|token| token == "sector-concentration:"),
            "the refusal does not name sector-concentration as the control that fired: {refusal}"
        );
        Ok(())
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
