//! The default-cycle probe of decision 9 (`docs/blueprint/owner-decisions-2026-11-28.md`).
//!
//! Drives the fast brain exactly as a deployed node on committed
//! configuration does — `node::step_with` over `Feed::synthetic` at the
//! committed seed and cadence, `PlatformConfig::default()`, the committed
//! `data/datasets/universe.json` and `LimitSet::conservative_default()`, the
//! set `load_risk_limits` ships when `QIP_RISK_LIMITS_PATH` is unset — and
//! says, for every cycle, which stage stopped the thesis and at what
//! confidence.
//!
//! It lives under `tests/` because it is not shipped: it chooses the
//! shipped limit set for itself, as `load_risk_limits` does when
//! `QIP_RISK_LIMITS_PATH` is unset, which only a composition root may do
//! (`qip-acceptance` `security.rs`).
//!
//! It exists because the measurement it reproduces was first taken by a
//! probe nobody committed, and a number nobody can rerun is a number nobody
//! can check. It asserts nothing: it is an instrument, and the test that
//! pins the signal it sweeps is `qip-market-ingestion/tests/signal.rs`.
//!
//! ```text
//! cargo +1.94.1 test --release -p qip-fastbrain --test default_cycle_probe -- <cycles> [step_ms] [signal_strength] [start_secs]
//! ```
//!
//! `cycles` is required (without it the target exits at once, so `cargo
//! test` never runs a measurement). `step_ms` defaults to the committed
//! cadence, `DEFAULT_CYCLE_INTERVAL`, `signal_strength` to the shipped
//! `EnvironmentConfig::signal_strength`, and `start_secs` to 2025-11-29
//! 08:00 UTC, outside the synthetic session. The 2026-11-22 probe this
//! reproduces ran 900 cycles at 300,000 ms.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use qip_core::{Clock, Duration, ManualClock, SystemClock, Timestamp};
use qip_fastbrain::config::{DEFAULT_CYCLE_INTERVAL, FastBrainConfig};
use qip_fastbrain::feed::Feed;
use qip_fastbrain::node;
use qip_fastbrain::roster::MAXIMUM_BUDGET;
use qip_kernel::bus_bridge::SensePath;
use qip_kernel::{Platform, PlatformConfig, Stage};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// A fixed start, so the probe is reproducible. The deployed node starts on
/// the wall clock, and the start matters: the synthetic world's volatility
/// and activity follow the time of day, so a run inside the session
/// (pass `start_secs`) sees different anomalies from one outside it.
const START_SECS: i64 = 1_764_403_200;

fn main() -> qip_core::error::Result<()> {
    // CI runs tests through nextest, which first asks every test binary for
    // its tests with `--list --format terse` and refuses the whole run if any
    // line does not end in ": test" or ": benchmark". This target is a
    // measurement with no test in it, so it answers that question with an
    // empty list. Printing the usage line here instead failed the `nodes`
    // partition before a single test ran.
    if std::env::args().any(|arg| arg == "--list") {
        return Ok(());
    }
    let mut args = std::env::args().skip(1);
    // `cargo test` runs every test target; this one measures for minutes
    // and asserts nothing, so with no cycle count it says how to run it and
    // stops.
    let Some(cycles) = args.next().and_then(|v| v.parse::<u64>().ok()) else {
        println!(
            "default_cycle_probe: a measurement, not run by default; pass a cycle count, e.g. \
             cargo +1.94.1 test --release -p qip-fastbrain --test default_cycle_probe -- 1000"
        );
        return Ok(());
    };
    let step = args
        .next()
        .and_then(|v| v.parse::<i64>().ok())
        .map(Duration::from_millis)
        .unwrap_or(DEFAULT_CYCLE_INTERVAL);
    let signal: f64 = args
        .next()
        .and_then(|v| v.parse().ok())
        .unwrap_or(qip_market_ingestion::synthetic::EnvironmentConfig::default().signal_strength);
    let start = Timestamp::from_secs(
        args.next()
            .and_then(|v| v.parse().ok())
            .unwrap_or(START_SECS),
    );
    let seed = FastBrainConfig::default().seed;

    let manual = Arc::new(ManualClock::new(start));
    let clock: Arc<dyn Clock> = manual.clone();
    let config = PlatformConfig::default();
    let context = qip_core::Context::new(clock, config.seed);
    let catalogue =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../data/datasets/universe.json");
    let text = std::fs::read_to_string(&catalogue)
        .map_err(|error| qip_core::error::Error::io(format!("the catalogue: {error}")))?;
    let universe = qip_financial::catalogue::load(&text, SystemClock.now())?.universe;
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    // The in-memory log's ceiling, as `main.rs` installs it on the committed
    // `memory` store (ADR 0748). PROBE_UNBOUNDED leaves it off, to measure
    // what the bound changes.
    if std::env::var_os("PROBE_UNBOUNDED").is_none() {
        platform.bound_memory_log(qip_fastbrain::config::MEMORY_LOG_CEILING_BYTES)?;
    }
    let mut feed = Feed::synthetic_with_signal(seed, step, start, signal);
    let mut sensing = SensePath::new(&platform)?;

    let mut stopped_at: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut confidences: BTreeMap<String, u64> = BTreeMap::new();
    let mut first_thesis = None;
    let mut first_release = None;
    let mut proposed = 0usize;
    let mut released = 0usize;
    for n in 1..=cycles {
        let now = start.saturating_add(Duration::from_nanos(step.as_nanos() * n as i64));
        manual.set(now);
        let outcome = node::step_with(&mut sensing, &mut platform, &mut feed, now, MAXIMUM_BUDGET)?;
        let report = &outcome.report;
        let reason = report.stage(Stage::Reason).map(|s| s.detail.clone());
        let decide = report.stage(Stage::Decide).map_or(0, |s| s.produced);
        let act = report.stage(Stage::Act).map_or(0, |s| s.produced);
        proposed += decide;
        released += act;
        let reason = reason.unwrap_or_default();
        let confidence = reason
            .split(" at confidence ")
            .nth(1)
            .map(|rest| rest.chars().take(4).collect::<String>());
        let stop = if reason.starts_with("nothing in the queue to reason about: all") {
            "reason: every queued question declined, waiting on new evidence"
        } else if reason.starts_with("nothing in the queue") {
            "discover: nothing queued"
        } else if reason.contains("hypothesis rejected") {
            "reason: hypothesis rejected"
        } else if decide == 0 {
            "decide: nothing proposed"
        } else if act == 0 {
            "act: nothing released"
        } else {
            "act: released"
        };
        *stopped_at.entry(stop).or_default() += 1;
        if let Some(confidence) = &confidence {
            *confidences.entry(confidence.clone()).or_default() += 1;
            first_thesis.get_or_insert(n);
        }
        // The question REASON actually asked this cycle, which under decision
        // 24 is not necessarily the head of the queue.
        let asked = confidence.as_ref().and_then(|_| {
            platform.reason_routing().and_then(|routing| {
                platform
                    .queue()
                    .iter()
                    .find(|o| o.opportunity_id.as_str() == routing.opportunity_id)
            })
        });
        let head = asked
            .and_then(|o| o.anomalies.first().map(|a| (o.headline.clone(), a)))
            .map(|(headline, a)| {
                format!(
                    "; asked '{headline}' ({:?} by {}, z {:.2}, n {})",
                    a.kind, a.detector, a.z_score, a.sample_size
                )
            })
            .unwrap_or_default();
        if confidence.is_some() && std::env::var_os("PROBE_DETAIL").is_some() {
            for stage in [Stage::Reason, Stage::Decide, Stage::Act] {
                if let Some(outcome) = report.stage(stage) {
                    println!(
                        "  {}: {} | problems {:?}",
                        stage.as_str(),
                        outcome.detail,
                        outcome.problems
                    );
                }
            }
        }
        if act > 0 && first_release.is_none() {
            first_release = Some(n);
        }
        // PROBE_STOP_ON_RELEASE ends the run at the first release: the
        // in-memory log grows by about 0.8 MB a cycle, so a sweep that ran
        // every strength to 20,000 cycles would not fit in the container.
        let stop_now =
            first_release.is_some() && std::env::var_os("PROBE_STOP_ON_RELEASE").is_some();
        println!(
            "cycle {n}: {stop}; confidence {}; decide {decide}; act {act}; queued {}{head}",
            confidence.as_deref().unwrap_or("-"),
            platform.queue().len()
        );
        if stop_now {
            break;
        }
        // PROBE_MEMORY: every 500 cycles, the process's resident set beside
        // the event log's record count and serialised size, so the per-cycle
        // growth can be put on a component rather than on the process.
        if n % 500 == 0 && std::env::var_os("PROBE_MEMORY").is_some() {
            let resident_kib = std::fs::read_to_string("/proc/self/status")
                .ok()
                .and_then(|status| {
                    status
                        .lines()
                        .find(|line| line.starts_with("VmRSS:"))
                        .and_then(|line| line.split_whitespace().nth(1))
                        .and_then(|kib| kib.parse::<u64>().ok())
                })
                .unwrap_or(0);
            let records = platform.event_log().records();
            let mut by_topic: BTreeMap<String, (u64, u64)> = BTreeMap::new();
            let mut log_bytes = 0u64;
            for record in records {
                let bytes = serde_json::to_vec(&record.event).map_or(0, |v| v.len() as u64);
                log_bytes += bytes;
                let entry = by_topic
                    .entry(format!("{:?}", record.event.topic))
                    .or_default();
                entry.0 += 1;
                entry.1 += bytes;
            }
            let mut heaviest: Vec<(String, (u64, u64))> = by_topic.into_iter().collect();
            heaviest.sort_by(|a, b| b.1.1.cmp(&a.1.1));
            println!(
                "memory at cycle {n}: rss {resident_kib} KiB; event log {} record(s), {} byte(s) \
                 serialised; heaviest topics {:?}",
                records.len(),
                log_bytes,
                heaviest.iter().take(5).collect::<Vec<_>>()
            );
            // The retained collections outside the log, each as (count,
            // serialised bytes), so a structure that grows with cycles shows
            // up beside the log the bound already holds.
            fn sized<T: serde::Serialize>(items: &[T]) -> (usize, usize) {
                (
                    items.len(),
                    serde_json::to_vec(items).map_or(0, |bytes| bytes.len()),
                )
            }
            let prices: usize = platform.price_history().values().map(Vec::len).sum();
            println!(
                "retained at cycle {n}: predictions {:?}; precedents {:?}; evaluations {:?}; \
                 decision_uncertainties {:?}; proposals {:?}; reaction_episodes {:?}; \
                 market_events {:?}; price points {prices}; open questions {}",
                sized(platform.predictions()),
                sized(platform.precedents()),
                sized(platform.evaluations()),
                platform.decision_uncertainties().len(),
                sized(platform.proposals()),
                sized(platform.reaction_episodes()),
                sized(platform.market_events()),
                platform.model_tournament().open_questions().count(),
            );
            fn bytes<T: serde::Serialize + ?Sized>(value: &T) -> usize {
                serde_json::to_vec(value).map_or(0, |b| b.len())
            }
            println!(
                "components at cycle {n}: world facts {}; outcomes {}; research episodes {}; \
                 self_model {}; tournament {}; metrics {}; journal records {}",
                platform.world().graph().fact_count(),
                bytes(platform.outcomes()),
                platform.research_memory().episode_count(),
                bytes(platform.self_model()),
                bytes(platform.model_tournament()),
                bytes(&platform.telemetry().metrics.snapshot()),
                platform.journal().len(),
            );
        }
    }
    let fills = platform.orders().fills();
    println!(
        "fills booked: {}; positions at cost: {:?}",
        fills.len(),
        platform.positions_at_cost()
    );
    let log = platform.event_log();
    // The panel on the last cycle that formed a thesis: who read the
    // question which way, and how hard, so a reader can see what held the
    // confidence where it was.
    let runs: Vec<qip_kernel::agent_journal::AgentRunJournal> = platform
        .replay_journal(
            &qip_events::EventFilter::new().topic(qip_events::Topic::AgentRunCompleted),
        )?
        .into_iter()
        .filter_map(|event| {
            event
                .decode::<qip_kernel::agent_journal::AgentRunJournal>()
                .ok()
        })
        .map(|envelope| envelope.body)
        .collect();
    if let Some(last) = runs.last().map(|run| run.cycle) {
        println!("--- the panel on cycle {last}");
        for run in runs.iter().filter(|run| run.cycle == last) {
            if let Some(finding) = &run.record.finding {
                println!(
                    "{}: {:?} {:?} conviction {:.2}: {}",
                    run.record.agent_id,
                    finding.status,
                    finding.direction,
                    finding.conviction,
                    finding.claim.chars().take(160).collect::<String>()
                );
            }
        }
    }
    println!(
        "--- {cycles} cycles at {} ms, seed {seed}",
        step.as_millis()
    );
    println!("first cycle with a thesis: {first_thesis:?}");
    println!("first cycle ACT released an order: {first_release:?}");
    for (stop, count) in &stopped_at {
        println!("stopped at {stop}: {count}");
    }
    for (confidence, count) in &confidences {
        println!("thesis confidence {confidence}: {count}");
    }
    println!("proposals counted at DECIDE: {proposed}; releases counted at ACT: {released}");
    for topic in [
        qip_events::Topic::OrderProposed,
        qip_events::Topic::OrderFilled,
        qip_events::Topic::SourceAlphaScored,
    ] {
        println!(
            "{topic:?} in the retained log: {}",
            log.by_topic(topic).len()
        );
    }
    Ok(())
}
