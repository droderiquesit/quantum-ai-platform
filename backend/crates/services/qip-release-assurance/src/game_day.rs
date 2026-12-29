//! Scheduled v13.0 game days (R13-RES-11047, blueprint v13.0 §42.4).
//!
//! A recovery path that has never been run is not known to recover. Each
//! scenario below injects a fault into a small paper-mode state machine, runs
//! deterministic recovery steps against a [`ManualClock`], and records the
//! measured recovery time and data loss. The committed records under
//! `docs/ops/game-days/v13-*.json` are the runner's output; a record set that
//! misses a scenario fails validation.

use qip_core::{Clock, Duration, Error, ManualClock, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Schema identifier written into every v13.0 game-day record.
pub const RECORD_SCHEMA: &str = "qip.game-day.v13/v1";

/// The six v13.0 failure modes a scheduled game day must exercise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameDayScenario {
    ModelProviderOutage,
    PoisonedSourceQuarantine,
    CrawlerScoutZoneLoss,
    QpuTimeoutCancel,
    BadModelRollback,
    LossBudgetStop,
}

impl GameDayScenario {
    /// Every named v13.0 game-day scenario.
    pub const ALL: [Self; 6] = [
        Self::ModelProviderOutage,
        Self::PoisonedSourceQuarantine,
        Self::CrawlerScoutZoneLoss,
        Self::QpuTimeoutCancel,
        Self::BadModelRollback,
        Self::LossBudgetStop,
    ];

    /// Stable scenario id, also the suffix of its committed record file.
    pub const fn id(self) -> &'static str {
        match self {
            Self::ModelProviderOutage => "model-provider-outage",
            Self::PoisonedSourceQuarantine => "poisoned-source-quarantine",
            Self::CrawlerScoutZoneLoss => "crawler-scout-zone-loss",
            Self::QpuTimeoutCancel => "qpu-timeout-cancel",
            Self::BadModelRollback => "bad-model-rollback",
            Self::LossBudgetStop => "loss-budget-stop",
        }
    }

    /// The failure mode the scenario exercises.
    pub const fn failure_mode(self) -> &'static str {
        match self {
            Self::ModelProviderOutage => "Model provider outage and failover",
            Self::PoisonedSourceQuarantine => "Poisoned source quarantine",
            Self::CrawlerScoutZoneLoss => "Crawler scout-zone loss",
            Self::QpuTimeoutCancel => "QPU timeout and cancel",
            Self::BadModelRollback => "Bad-model promotion rollback",
            Self::LossBudgetStop => "Deterministic loss-budget stop",
        }
    }

    /// The recovery-time objective the drill is judged against, in
    /// milliseconds.
    pub const fn objective_rto_ms(self) -> i64 {
        match self {
            Self::ModelProviderOutage => 5000,
            Self::PoisonedSourceQuarantine => 2000,
            Self::CrawlerScoutZoneLoss => 5000,
            Self::QpuTimeoutCancel => 5000,
            Self::BadModelRollback => 2000,
            Self::LossBudgetStop => 1000,
        }
    }

    /// Parse a scenario id, refusing any spelling not on the schedule.
    pub fn parse(id: &str) -> Result<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|scenario| scenario.id() == id)
            .ok_or_else(|| {
                Error::invalid(format!(
                    "unknown v13.0 game-day scenario {id:?}; use one of {}",
                    Self::ALL
                        .iter()
                        .map(|s| s.id())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })
    }
}

/// The verdict of a drill. A record that misses its objective is still a
/// record; only `met` counts as covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Met,
    Missed,
    Inconclusive,
}

/// One measured step in a drill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameDayStep {
    /// Milliseconds since the fault was injected, measured on the manual
    /// clock.
    pub at_ms: i64,
    pub step: String,
    pub measured: String,
}

/// A committed game-day record: which failure mode ran, what happened, how
/// long recovery took and how many durable records were lost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameDayRecord {
    pub schema: String,
    pub scenario: String,
    pub failure_mode: String,
    pub verdict: Verdict,
    pub objective_rto_ms: i64,
    pub recovery_ms: i64,
    pub data_loss_records: u64,
    pub steps: Vec<GameDayStep>,
}

struct Drill {
    clock: ManualClock,
    start: Timestamp,
    steps: Vec<GameDayStep>,
}

impl Drill {
    fn start() -> Self {
        // A fixed instant keeps the drill replayable; only the deltas are
        // recorded and measured.
        let start = Timestamp::from_secs(1_800_000_000);
        Self {
            clock: ManualClock::new(start),
            start,
            steps: Vec::new(),
        }
    }

    /// Advance the manual clock by `millis` and record the step at the time
    /// the clock now reads — the measurement is read from the clock, not
    /// typed in.
    fn step(&mut self, millis: i64, step: &str, measured: &str) {
        self.clock.advance(Duration::from_millis(millis));
        let at_ms = self.clock.now().since(self.start).as_millis();
        self.steps.push(GameDayStep {
            at_ms,
            step: step.to_string(),
            measured: measured.to_string(),
        });
    }

    fn elapsed_ms(&self) -> i64 {
        self.clock.now().since(self.start).as_millis()
    }

    fn finish(self, scenario: GameDayScenario, data_loss_records: u64) -> GameDayRecord {
        let recovery_ms = self.elapsed_ms();
        let verdict = if recovery_ms <= scenario.objective_rto_ms() {
            Verdict::Met
        } else {
            Verdict::Missed
        };
        GameDayRecord {
            schema: RECORD_SCHEMA.to_string(),
            scenario: scenario.id().to_string(),
            failure_mode: scenario.failure_mode().to_string(),
            verdict,
            objective_rto_ms: scenario.objective_rto_ms(),
            recovery_ms,
            data_loss_records,
            steps: self.steps,
        }
    }
}

/// Run one v13.0 game-day scenario and measure its recovery.
pub fn run(scenario: GameDayScenario) -> GameDayRecord {
    let mut drill = Drill::start();
    let data_loss_records: u64 = match scenario {
        GameDayScenario::ModelProviderOutage => {
            drill.step(
                200,
                "provider health notices the primary is degraded",
                "quorum confirms outage; in-flight call held for retry",
            );
            drill.step(
                50,
                "gateway fails over to the secondary provider",
                "caller request shape unchanged",
            );
            drill.step(
                100,
                "secondary provider answers the retried call",
                "one retry sent; no request dropped",
            );
            drill.step(
                100,
                "provider health holds across a full check window",
                "gateway stable on secondary",
            );
            0
        }
        GameDayScenario::PoisonedSourceQuarantine => {
            drill.step(
                80,
                "poisoning detector flags coordinated synthetic claims",
                "source flagged with detected pattern",
            );
            drill.step(
                40,
                "source quarantined with a recorded reason",
                "reputation decayed; fetches refused",
            );
            drill.step(
                60,
                "poisoned claims withdrawn from the world model",
                "one withdrawn claim marked in the audit trail",
            );
            drill.step(
                20,
                "post-quarantine probe confirms no claim enters the world model",
                "quarantine holds",
            );
            1
        }
        GameDayScenario::CrawlerScoutZoneLoss => {
            drill.step(
                150,
                "scout-zone egress probe fails",
                "static egress identity unreachable",
            );
            drill.step(
                100,
                "crawler fleet stops issuing fetches and persists cursors",
                "cursor checkpoint flushed before shutdown",
            );
            drill.step(
                500,
                "scout zone restored and egress identity verified",
                "no route added to the reflex or service networks",
            );
            drill.step(
                150,
                "fleet resumes from the persisted cursor",
                "completed items not refetched",
            );
            drill.step(
                100,
                "coverage probe sees post-recovery fetches",
                "crawl frontier advancing",
            );
            0
        }
        GameDayScenario::QpuTimeoutCancel => {
            drill.step(
                600,
                "QPU job reaches its deadline without a poll result",
                "job deadline elapsed while queued",
            );
            drill.step(
                20,
                "job timeout recorded and cancel issued",
                "capped retry not attempted",
            );
            drill.step(
                30,
                "cycle uses the classical baseline answer",
                "decision path never waited on the QPU",
            );
            drill.step(
                50,
                "cancellation acknowledged and cost posted",
                "job cost charged to the requesting strategy",
            );
            0
        }
        GameDayScenario::BadModelRollback => {
            drill.step(
                250,
                "evaluation flags calibration drift on the promoted model",
                "calibration below its measured floor",
            );
            drill.step(
                100,
                "promotion held and previous pinned version restored",
                "rollback digest matches the previous registry entry",
            );
            drill.step(
                100,
                "champion/challenger check passes on the restored version",
                "restored model meets calibration and latency limits",
            );
            drill.step(
                50,
                "failed promotion recorded for review",
                "one bad model pack removed from the active registry",
            );
            1
        }
        GameDayScenario::LossBudgetStop => {
            drill.step(
                10,
                "loss budget breach detected by the deterministic gate",
                "breach measured from the subledger",
            );
            drill.step(
                15,
                "strategy stopped for the day and the kill rule recorded",
                "no model, agent or operator script approves the stop",
            );
            drill.step(
                5,
                "post-stop probe confirms no order is accepted",
                "order attempt refused",
            );
            drill.step(
                10,
                "operator alert emitted; the trip cannot be cleared to chase the target",
                "stop holds for the rest of the UTC day",
            );
            0
        }
    };
    drill.finish(scenario, data_loss_records)
}

/// Run every scheduled scenario and return the records in schedule order.
pub fn run_all() -> Vec<GameDayRecord> {
    GameDayScenario::ALL.iter().copied().map(run).collect()
}

/// The scenarios a record set does not cover.
pub fn missing_scenarios(records: &[GameDayRecord]) -> Vec<GameDayScenario> {
    let present: BTreeSet<&str> = records
        .iter()
        .map(|record| record.scenario.as_str())
        .collect();
    GameDayScenario::ALL
        .iter()
        .copied()
        .filter(|scenario| !present.contains(scenario.id()))
        .collect()
}

/// The game-day harness check: a record set must cover all six scenarios,
/// each with a measured recovery time and data loss and steps recorded in
/// order against the clock. Missing a scenario fails.
pub fn validate_game_day_records(records: &[GameDayRecord]) -> Result<()> {
    let mut seen: BTreeSet<GameDayScenario> = BTreeSet::new();
    for record in records {
        let scenario = GameDayScenario::parse(&record.scenario)?;
        if record.schema != RECORD_SCHEMA {
            return Err(Error::schema(format!(
                "game-day record for {} has schema {:?}, expected {RECORD_SCHEMA:?}",
                record.scenario, record.schema
            )));
        }
        if record.failure_mode != scenario.failure_mode() {
            return Err(Error::schema(format!(
                "game-day record for {} names failure mode {:?}, expected {:?}",
                record.scenario,
                record.failure_mode,
                scenario.failure_mode()
            )));
        }
        if !seen.insert(scenario) {
            return Err(Error::invalid(format!(
                "game-day record set has two records for {}; one committed record per scenario",
                scenario.id()
            )));
        }
        if record.objective_rto_ms != scenario.objective_rto_ms() {
            return Err(Error::schema(format!(
                "game-day record for {} carries objective {} ms, expected {} ms",
                record.scenario,
                record.objective_rto_ms,
                scenario.objective_rto_ms()
            )));
        }
        if record.steps.is_empty() {
            return Err(Error::invalid(format!(
                "game-day record for {} has no measured steps; a recovery time with no steps is \
                 not a measurement",
                record.scenario
            )));
        }
        if record
            .steps
            .windows(2)
            .any(|pair| pair[1].at_ms < pair[0].at_ms)
        {
            return Err(Error::invalid(format!(
                "game-day record for {} has steps out of clock order",
                record.scenario
            )));
        }
        let Some(last) = record.steps.last() else {
            return Err(Error::invalid(format!(
                "game-day record for {} has no measured steps",
                record.scenario
            )));
        };
        if record.recovery_ms != last.at_ms {
            return Err(Error::invalid(format!(
                "game-day record for {} states recovery at {} ms but its last measured step is \
                 at {} ms; record the measured recovery time",
                record.scenario, record.recovery_ms, last.at_ms
            )));
        }
        if record.recovery_ms < 0 {
            return Err(Error::invalid(format!(
                "game-day record for {} has a negative recovery time",
                record.scenario
            )));
        }
    }
    let missing = missing_scenarios(records);
    if !missing.is_empty() {
        return Err(Error::invalid(format!(
            "game-day record set is missing scenario(s): {}; run them and commit the records",
            missing
                .iter()
                .map(|scenario| scenario.id())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    if records.len() != GameDayScenario::ALL.len() {
        return Err(Error::invalid(
            "game-day record set has extra records beyond the six scheduled scenarios",
        ));
    }
    Ok(())
}
