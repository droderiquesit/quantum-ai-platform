//! One objective for each of the eight critical paths, with its source series
//! and the rule that turns that series into good and total counts.
//!
//! Until 2026-10-11 each path named a series and nothing read it: two of the
//! eight names (`qip_model_package_age_seconds`, `qip_quantum_jobs_total`)
//! were recorded by nothing at all, and no code evaluated any objective from
//! a snapshot, so a critical path could miss its target and no number moved.
//! [`evaluate`] now reads a snapshot through each path's [`SourceRule`] and
//! [`record`] writes the result as fixed-label gauges, labelled only by the
//! objective names below.

use crate::metrics::{Metrics, Snapshot, labels, names};
use crate::slo::{Slo, SloStatus, SloWindow};

/// How a path's series becomes good and total counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRule {
    /// A counter labelled `outcome`; good is the named outcome's count and
    /// total is every outcome's.
    CounterOutcome { good: &'static str },
    /// A latency histogram; good is the observations in buckets whose upper
    /// bound is at or below the objective's threshold. Conservative by
    /// construction: an observation in a bucket straddling the threshold is
    /// counted bad, so bucketing can make the path look worse and never
    /// better.
    LatencyUnder,
    /// A counter labelled `outcome` where the named outcomes are the failures:
    /// total is every outcome's count, good is the total less those. For a
    /// rate the failure is the thing counted (a refusal, a conflict) and
    /// "good" is everything else the process did with the same input.
    CounterExcluding { bad: &'static [&'static str] },
    /// The path's series counts every unit of work and `bad` counts the
    /// ones that failed, both as counters: good is the first's total less
    /// the second's, total is the first's. For golden-signal pairs such as
    /// requests and errors, whose failures are a separate series rather
    /// than an outcome label on the first.
    TotalLessCounter { bad: &'static str },
    /// [`Self::TotalLessCounter`], except that only the `bad` series' counts
    /// whose `label` is one of `values` are failures. For a rate whose
    /// failures are one reason among several on a shared refusal counter:
    /// the fabric's schema rejections are `reason="schema_refused"` on the
    /// same series that counts quota, ACL and fencing refusals, and reading
    /// the whole series would charge the schema objective for every one.
    TotalLessLabelled {
        bad: &'static str,
        label: &'static str,
        values: &'static [&'static str],
    },
    /// The series is a gauge or an unlabelled counter that carries no
    /// good/total split. Evaluates unmeasured, and says so, rather than
    /// inventing a denominator.
    NotCountable,
    /// No series exists to read because the thing the objective measures is
    /// not built, and `why` says what is missing. Evaluates unmeasured
    /// whatever the registry holds. Distinct from [`Self::NotCountable`],
    /// which names a real series that carries no split: an objective here
    /// names [`NO_SOURCE_SERIES`], because naming a series nothing records
    /// would read, to anyone grepping for its writer, as a recording site
    /// somebody deleted.
    Unbuilt { why: &'static str },
}

/// The `source_series` of an objective whose rule is [`SourceRule::Unbuilt`]:
/// there is no series, and this says so rather than inventing one.
pub const NO_SOURCE_SERIES: &str = "";

/// An objective for one critical path, with the series that feeds it. A path
/// whose series nothing records evaluates with zero observations and so reads
/// as unmeasured ([`SloStatus::is_observed`]), never as met.
#[derive(Clone, Debug, PartialEq)]
pub struct CriticalPath {
    pub slo: Slo,
    /// The series whose good/total counts feed this objective.
    pub source_series: &'static str,
    pub rule: SourceRule,
}

impl CriticalPath {
    pub fn evaluate(&self, good: u64, total: u64) -> SloStatus {
        self.slo.evaluate(good, total)
    }

    /// Good and total counts read from `snapshot` under this path's rule.
    pub fn counts(&self, snapshot: &Snapshot) -> (u64, u64) {
        match self.rule {
            SourceRule::CounterOutcome { good } => (
                snapshot.counter(self.source_series, &labels([("outcome", good)])),
                snapshot.counter_total(self.source_series),
            ),
            SourceRule::LatencyUnder => {
                let threshold = self.slo.latency_threshold_ms.unwrap_or(f64::NEG_INFINITY);
                snapshot
                    .series
                    .iter()
                    .filter(|s| s.name == self.source_series)
                    .filter_map(|s| match &s.value {
                        crate::metrics::MetricValue::Histogram(h) => Some(h),
                        _ => None,
                    })
                    .fold((0, 0), |(good, total), h| {
                        let under: u64 = h
                            .bounds
                            .iter()
                            .zip(&h.counts)
                            .filter(|(bound, _)| **bound <= threshold)
                            .map(|(_, count)| *count)
                            .sum();
                        (good + under, total + h.count)
                    })
            }
            SourceRule::CounterExcluding { bad } => {
                let total = snapshot.counter_total(self.source_series);
                let failed: u64 = bad
                    .iter()
                    .map(|outcome| {
                        snapshot.counter(self.source_series, &labels([("outcome", outcome)]))
                    })
                    .sum();
                (total.saturating_sub(failed), total)
            }
            SourceRule::TotalLessCounter { bad } => {
                let total = snapshot.counter_total(self.source_series);
                (total.saturating_sub(snapshot.counter_total(bad)), total)
            }
            SourceRule::TotalLessLabelled { bad, label, values } => {
                let total = snapshot.counter_total(self.source_series);
                let failed: u64 = snapshot
                    .series
                    .iter()
                    .filter(|s| s.name == bad)
                    .filter(|s| {
                        s.labels
                            .get(label)
                            .is_some_and(|value| values.contains(&value.as_str()))
                    })
                    .filter_map(|s| match &s.value {
                        crate::metrics::MetricValue::Counter(v) => Some(*v),
                        _ => None,
                    })
                    .sum();
                (total.saturating_sub(failed), total)
            }
            SourceRule::NotCountable | SourceRule::Unbuilt { .. } => (0, 0),
        }
    }
}

/// The service name of the objectives the regional execution node evaluates
/// against its own registry. A path whose series only the node records is
/// evaluated there and nowhere else: the deep brain's registry never holds the
/// series, so evaluating it there would publish a permanent "unmeasured" for a
/// path that is in fact measured one process away.
pub const EDGE_NODE_SERVICE: &str = "edge-node";

/// The name of the outcome-to-ledger lag objective.
pub const LEDGER_LAG_OBJECTIVE: &str = "ledger-lag";
/// The name of the reconciliation mismatch age objective.
pub const LEDGER_MISMATCH_AGE_OBJECTIVE: &str = "ledger-mismatch-age";
/// The name of the transaction abort rate objective.
pub const LEDGER_ABORT_OBJECTIVE: &str = "ledger-abort-rate";
/// The most records a ledger partition may trail the broker's high watermark
/// by at a reading that still counts as keeping up. A declared figure, not a
/// measured one: nothing has run long enough to say what a healthy ledger's
/// lag is, and the objective exists so that when something has, the number
/// moves in one place.
pub const LEDGER_LAG_CEILING_RECORDS: f64 = 1000.0;
/// The longest a cell may stay parked, in seconds, at a reading that still
/// counts as reconciled. Declared like [`LEDGER_LAG_CEILING_RECORDS`], and
/// for the same reason: a gap resolves in seconds, an operator-held park by
/// definition does not, and five minutes separates the two without claiming
/// to know an operator's response time.
pub const LEDGER_MISMATCH_AGE_CEILING_SECONDS: f64 = 300.0;

/// Market-data freshness, decision latency, order/fill integrity, ledger
/// commit, reconciliation, model serving, data provenance, quantum job
/// success, model package freshness and the research queue's depth.
pub fn critical_path_slos() -> Vec<CriticalPath> {
    let p = |slo, source_series, rule| CriticalPath {
        slo,
        source_series,
        rule,
    };
    vec![
        // Market-data freshness (R12-OBS-7123): the age of the feed the cell
        // traded on, per venue per pass, recorded by `Cell::work`. This read
        // `EDGE_CAPABILITY_FRESHNESS` under `NotCountable` until 2026-10-18 -
        // a policy-feed gauge that says nothing about market data, and no
        // rule that could turn it into good and total counts - so the path
        // evaluated unmeasured in every process.
        market_data_freshness_path(EDGE_NODE_SERVICE, names::EDGE_BOOK_AGE_MS),
        // Decision latency: a pass from reading the feed to its decisions
        // acted on, timed by the node's pass meter around every pass that
        // ran. This named `EXECUTION_LATENCY_MS` and the fast brain until
        // 2026-10-18, a series no production site records, so the path was
        // unmeasured in every process while the node recorded the real one.
        p(
            Slo::latency(
                "decision-latency",
                EDGE_NODE_SERVICE,
                0.99,
                50.0,
                SloWindow::Day,
            ),
            names::EDGE_DECISION_LATENCY_MS,
            SourceRule::LatencyUnder,
        ),
        p(
            Slo::availability("order-fill-integrity", "execution", 1.0, SloWindow::Month),
            names::CENTRAL_FILLS_ATTRIBUTED,
            SourceRule::NotCountable,
        ),
        p(
            Slo::latency("ledger-commit", "ledger", 0.999, 100.0, SloWindow::Day),
            names::LEDGER_COMMIT_LATENCY_MS,
            SourceRule::LatencyUnder,
        ),
        // Reconciliation (R12-OBS-7127): the reconciliations the centre
        // judged clean, out of every one it judged. This named
        // `CENTRAL_RECONCILIATION_BREAKS` under `NotCountable` until
        // 2026-12-04, a counter of breaks with no count of the clean ones
        // beside it, so the path evaluated unmeasured in every process and a
        // centre that stopped reconciling read the same as one with nothing
        // to find. Recorded by `Platform::ingest_cell_report` and by the
        // LEARN stage after it reconciles the wallet.
        p(
            Slo::availability("reconciliation", "execution", 1.0, SloWindow::Month),
            names::CENTRAL_RECONCILIATIONS,
            SourceRule::CounterOutcome { good: "clean" },
        ),
        // Model serving: a promoted model whose package was written where
        // serving reads it, out of every promotion. Recorded by the deep
        // brain at the artifact write.
        p(
            Slo::availability("model-serving-package", "deepbrain", 0.99, SloWindow::Week),
            names::MODEL_PACKAGES,
            SourceRule::CounterOutcome { good: "written" },
        ),
        // Model serving proper (R12-OBS-7128): out of every request to serve
        // an artifact, the share the provider served. Recorded by
        // `Platform::serve_model`, which the deep brain's incumbent
        // comparison and promotion scoring go through. Beside the package
        // objective rather than replacing it: one asks whether the write
        // happened, this one whether the artifact can be served at all.
        p(
            Slo::availability("model-serving", "deepbrain", 0.99, SloWindow::Week),
            names::MODEL_SERVES,
            SourceRule::CounterOutcome { good: "served" },
        ),
        p(
            Slo::ratio_at_least(
                "data-provenance-lineage-completeness",
                "data",
                1.0,
                0.999,
                SloWindow::Day,
            ),
            // Records whose lineage reached the event log, out of every
            // record received. Recorded by the platform where it absorbs.
            names::DATA_LINEAGE_RECORDS,
            SourceRule::CounterOutcome { good: "linked" },
        ),
        // Quantum job success: attempts that produced a run, out of every
        // attempt. Recorded by the deep brain from the cycle's journalled
        // solver routing.
        p(
            Slo::availability("quantum-job-success", "deepbrain", 0.95, SloWindow::Week),
            names::QUANTUM_JOBS,
            SourceRule::CounterOutcome { good: "succeeded" },
        ),
        // Model package freshness and the training/evaluation backlog
        // (R12-OBS-9164): each is read from a counter of checks, recorded
        // where the age gauge and the queue-depth gauge are written, because
        // a gauge carries no good/total split.
        p(
            crate::slo::model_package_freshness(),
            names::MODEL_PACKAGE_FRESHNESS_CHECKS,
            SourceRule::CounterOutcome { good: "fresh" },
        ),
        p(
            crate::slo::research_queue_depth(),
            names::RESEARCH_QUEUE_CHECKS,
            SourceRule::CounterOutcome { good: "within" },
        ),
    ]
}

/// The AI objectives the requirement names beyond model freshness and the
/// research queue (R12-OBS-9164): calibration/drift, the quantum/classical
/// delta and agent tool failure. Declared beside the critical paths, not
/// among them, because tests hold `critical_path_slos` at a fixed length.
/// Evaluated by the deep brain with [`evaluate_ai`].
pub fn ai_objectives() -> Vec<CriticalPath> {
    vec![
        CriticalPath {
            slo: crate::slo::calibration_drift(),
            source_series: names::CALIBRATION_CHECKS,
            rule: SourceRule::CounterOutcome { good: "within" },
        },
        // Owner decisions 33.209 and 33.210: ratio 1.00 means every
        // harvested quantum result carries its classical baseline; the
        // delta itself is reported and may be negative. The series is
        // recorded by the outside-production benchmark lane, not the cycle.
        CriticalPath {
            slo: crate::slo::quantum_classical_delta(),
            source_series: names::QUANTUM_CLASSICAL_CHECKS,
            rule: SourceRule::CounterOutcome {
                good: "with_baseline",
            },
        },
        // An agent tool call is one capability invocation through
        // `AgentContext::authorise` (owner decision 13 of 2026-11-29). Good
        // is `granted`; `denied` and a tool-call budget refusal
        // (`budget_refused`) are bad. Until 2026-11-29 this objective was
        // declared unbuilt, on the premise that nothing called a tool and
        // saw it fail; every journaled run's access records are that call.
        CriticalPath {
            slo: crate::slo::agent_tool_failure(),
            source_series: names::AGENT_TOOL_CALLS,
            rule: SourceRule::CounterOutcome { good: "granted" },
        },
    ]
}

/// [`ai_objectives`] evaluated against one snapshot, in declaration order.
pub fn evaluate_ai(snapshot: &Snapshot) -> Vec<SloStatus> {
    ai_objectives()
        .iter()
        .map(|path| {
            let (good, total) = path.counts(snapshot);
            path.evaluate(good, total)
        })
        .collect()
}

/// The name of the service request-latency objective.
pub const SERVICE_LATENCY_OBJECTIVE: &str = "service-request-latency";
/// The name of the service error-rate objective.
pub const SERVICE_ERROR_OBJECTIVE: &str = "service-error-rate";
/// The name of the service saturation objective.
pub const SERVICE_SATURATION_OBJECTIVE: &str = "service-saturation";
/// The name of the dependency-circuit objective.
pub const MESH_CIRCUIT_OBJECTIVE: &str = "mesh-circuit-closed";
/// The saturation ratio above which a reading counts as over. A declared
/// figure, not a measured one, like [`LEDGER_LAG_CEILING_RECORDS`]: at 0.8 of
/// capacity a unit of work has no headroom for the next one's variance, and
/// nothing has run long enough to say what a healthy deep brain's is.
pub const SERVICE_SATURATION_CEILING: f64 = 0.8;
/// Objectives the golden-signal catalogue has no row for because the platform
/// they would measure does not exist. Named so that their absence is a
/// decision someone can read and not an omission nobody noticed.
pub const NOT_APPLICABLE_SERVICE_OBJECTIVES: &[(&str, &str)] = &[(
    "pod-disruption",
    "every workload runs on Cloud Run or Compute Engine; the only GKE cluster is the GitOps \
     control plane (ADR 0036) and runs no trading binary, so there is no pod for a \
     disruption budget to protect",
)];

/// The service-level objectives (R12-OBS-9161): request latency, error rate
/// and saturation read from the golden signals the deep brain records, and
/// the uplink circuit read from the series the node records. Declared beside
/// the critical paths and not among them, like [`ledger_objectives`], because
/// `critical_path_slos` is one objective per critical path and a test holds
/// it at eight.
///
/// The first three are evaluated by the deep brain, whose registry holds the
/// golden signals; the circuit is evaluated by the node. Declared targets,
/// not measured ones.
pub fn service_objectives() -> Vec<CriticalPath> {
    let p = |slo, source_series, rule| CriticalPath {
        slo,
        source_series,
        rule,
    };
    vec![
        p(
            Slo::latency(
                SERVICE_LATENCY_OBJECTIVE,
                "deepbrain",
                0.99,
                1000.0,
                SloWindow::Day,
            ),
            names::SERVICE_LATENCY_MS,
            SourceRule::LatencyUnder,
        ),
        p(
            Slo::availability(SERVICE_ERROR_OBJECTIVE, "deepbrain", 0.99, SloWindow::Day),
            names::SERVICE_REQUESTS,
            SourceRule::TotalLessCounter {
                bad: names::SERVICE_ERRORS,
            },
        ),
        p(
            Slo::backlog_at_most(
                SERVICE_SATURATION_OBJECTIVE,
                "deepbrain",
                SERVICE_SATURATION_CEILING,
                0.99,
                SloWindow::Hour,
            ),
            names::SERVICE_SATURATION_CHECKS,
            SourceRule::CounterOutcome { good: "within" },
        ),
        p(
            Slo::availability(
                MESH_CIRCUIT_OBJECTIVE,
                EDGE_NODE_SERVICE,
                0.99,
                SloWindow::Day,
            ),
            names::EDGE_MESH_CIRCUIT_CHECKS,
            SourceRule::CounterOutcome { good: "closed" },
        ),
    ]
}

/// The ledger's other three objectives (R12-OBS-9162), declared beside the
/// eight critical paths and not among them: `critical_path_slos` is one
/// objective per critical path and a test holds it at eight, while these are
/// the ledger's own refinement of its path, evaluated only by `qip-ledgerd`
/// against the registry that records their series. Kept out of the catalogue
/// the deep brain evaluates, which would publish them as permanently
/// unmeasured from a registry that never holds a ledger series.
///
/// Outcome-to-ledger lag and reconciliation mismatch age are backlogs: each
/// reading of the gauge is judged against the ceiling and counted `within` or
/// `over` on a checks series, which is what the rule reads. The ceilings are
/// the declaration's, in one place; the recorder reads them from here.
/// Transaction abort rate is the commits the ledger refused or found in
/// conflict, out of every commit it decided.
pub fn ledger_objectives() -> Vec<CriticalPath> {
    let p = |slo, source_series, rule| CriticalPath {
        slo,
        source_series,
        rule,
    };
    vec![
        p(
            Slo::backlog_at_most(
                LEDGER_LAG_OBJECTIVE,
                "ledger",
                LEDGER_LAG_CEILING_RECORDS,
                0.99,
                SloWindow::Hour,
            ),
            names::LEDGER_LAG_CHECKS,
            SourceRule::CounterOutcome { good: "within" },
        ),
        p(
            Slo::backlog_at_most(
                LEDGER_MISMATCH_AGE_OBJECTIVE,
                "ledger",
                LEDGER_MISMATCH_AGE_CEILING_SECONDS,
                0.99,
                SloWindow::Hour,
            ),
            names::LEDGER_MISMATCH_AGE_CHECKS,
            SourceRule::CounterOutcome { good: "within" },
        ),
        p(
            Slo::availability(LEDGER_ABORT_OBJECTIVE, "ledger", 0.999, SloWindow::Day),
            names::LEDGER_COMMITS,
            SourceRule::CounterExcluding {
                bad: &["conflict", "refused"],
            },
        ),
    ]
}

/// The service name the fabric's objectives are declared under, as
/// [`crate::slo::fabric_archive_backlog`] already declares its own.
pub const FABRIC_SERVICE: &str = "fabric";
/// The name of the publish-quorum p99 objective.
pub const FABRIC_PUBLISH_QUORUM_OBJECTIVE: &str = "fabric-publish-quorum-p99";
/// The name of the broker availability objective.
pub const FABRIC_BROKER_AVAILABILITY_OBJECTIVE: &str = "fabric-broker-availability";
/// The name of the partition under-replication objective.
pub const FABRIC_UNDER_REPLICATION_OBJECTIVE: &str = "fabric-partition-under-replication";
/// The name of the consumer lag objective.
pub const FABRIC_CONSUMER_LAG_OBJECTIVE: &str = "fabric-consumer-lag";
/// The name of the cross-region mirror lag objective.
pub const FABRIC_MIRROR_LAG_OBJECTIVE: &str = "fabric-mirror-lag";
/// The name of the schema reject rate objective.
pub const FABRIC_SCHEMA_REJECT_OBJECTIVE: &str = "fabric-schema-reject-rate";
/// The longest a P0/P1 publish may wait for its quorum acknowledgement, in
/// milliseconds, at a reading that still counts as good. A declared figure,
/// like [`LEDGER_LAG_CEILING_RECORDS`]: nothing here has timed a Spanner
/// commit in a deployment. 100 is a bound of `Histogram::latency_ms`, so the
/// conservative straddling rule of [`SourceRule::LatencyUnder`] judges the
/// figure as written rather than the next bucket down.
pub const FABRIC_PUBLISH_QUORUM_THRESHOLD_MS: f64 = 100.0;
/// The most records a consumer group may trail a partition's high watermark
/// by at a reading that still counts as keeping up. Declared, as the
/// ledger's is, and the same figure: the ledger is the fabric's first
/// consumer group, and two ceilings for one lag would disagree about it.
pub const FABRIC_CONSUMER_LAG_CEILING_RECORDS: f64 = 1000.0;

/// The most committed records the second-region mirror may still have to
/// acknowledge at a reading that still counts as replicated: none. For the
/// replication-factor-one broker (ADR 0100 §3) the mirror is the only second
/// copy (ADR 0119), so a record it has not acknowledged is held in one region
/// and the partition holding it is under-replicated at that reading
/// (decisions 33.174 and 33.208, R12-OBS-9160). Zero is the definition, not a
/// tolerance; what the target admits is the fraction of readings it may miss.
pub const FABRIC_UNDER_REPLICATION_CEILING_RECORDS: f64 = 0.0;
/// The most committed records the mirror may trail the source by at a reading
/// that still counts as keeping up. Declared, as the consumer's is, and the
/// same figure for the same reason: two ceilings for one kind of lag would
/// disagree about it. ADR 0119 §2 bounds lag "by a stated figure" per stream
/// and no stream has committed one (every `mirroring` is `none`), so this is
/// a proposed ruling, not a measurement, and the owner replaces it with the
/// stream's own bound when one exists.
pub const FABRIC_MIRROR_LAG_CEILING_RECORDS: f64 = FABRIC_CONSUMER_LAG_CEILING_RECORDS;

/// The fabric's objectives (R12-OBS-9160): publish quorum p99, broker
/// availability, partition under-replication, consumer lag, mirror lag,
/// archive lag and schema reject rate, each with its target and the series
/// `qip-fabricd` records for it. Declared beside the critical paths and not
/// among them, like [`ledger_objectives`], and evaluated only by
/// `qip-fabricd`, whose registry is the one that holds these series; the
/// deep brain would publish each as permanently unmeasured.
///
/// Two of the seven (under-replication and mirror lag) are read from series
/// the second-region mirror writes when it runs. A broker that runs no mirror,
/// which is every broker today, records neither, so both publish zero
/// observations and no budget rather than a budget a dashboard would read as
/// healthy.
///
/// Targets and ceilings are declared, not measured against a healthy
/// fabric: nothing has run long enough to say what one looks like.
pub fn fabric_objectives() -> Vec<CriticalPath> {
    let p = |slo, source_series, rule| CriticalPath {
        slo,
        source_series,
        rule,
    };
    vec![
        // The managed log's answer to a P0/P1 commit, timed per commit by
        // `qip-fabricd`'s managed-log decorator (ADR 0111 Amendment 1). Every
        // answer is an observation, a fence or a conflict included: the
        // producer waited that long for the quorum to say anything. A broker
        // with no managed log has no quorum, records nothing, and publishes
        // this with zero observations and no budget.
        p(
            Slo::latency(
                FABRIC_PUBLISH_QUORUM_OBJECTIVE,
                FABRIC_SERVICE,
                0.99,
                FABRIC_PUBLISH_QUORUM_THRESHOLD_MS,
                SloWindow::Day,
            ),
            names::EVENT_FABRIC_QUORUM_ACK_MS,
            SourceRule::LatencyUnder,
        ),
        // Each evaluation reads the listener's `serving` gauge once and
        // counts the reading; a gauge alone keeps only its last value.
        p(
            Slo::availability(
                FABRIC_BROKER_AVAILABILITY_OBJECTIVE,
                FABRIC_SERVICE,
                0.999,
                SloWindow::Day,
            ),
            names::EVENT_FABRIC_SERVING_CHECKS,
            SourceRule::CounterOutcome { good: "serving" },
        ),
        // Decisions 33.174 and 33.208: under-replication of the RF1 broker is
        // the records the second-region mirror has not yet acknowledged,
        // read at each mirror pass from the lag series the mirror writes.
        p(
            Slo {
                description: "fraction of mirror readings at which every committed record \
                               had been acknowledged by the second-region mirror"
                    .into(),
                ..Slo::backlog_at_most(
                    FABRIC_UNDER_REPLICATION_OBJECTIVE,
                    FABRIC_SERVICE,
                    FABRIC_UNDER_REPLICATION_CEILING_RECORDS,
                    0.999,
                    SloWindow::Day,
                )
            },
            names::FABRIC_UNDER_REPLICATION_CHECKS,
            SourceRule::CounterOutcome { good: "within" },
        ),
        // Each group-lag reading, judged against the ceiling where the lag
        // becomes known: a group commit or a lag query.
        p(
            Slo::backlog_at_most(
                FABRIC_CONSUMER_LAG_OBJECTIVE,
                FABRIC_SERVICE,
                FABRIC_CONSUMER_LAG_CEILING_RECORDS,
                0.99,
                SloWindow::Hour,
            ),
            names::EVENT_FABRIC_GROUP_LAG_CHECKS,
            SourceRule::CounterOutcome { good: "within" },
        ),
        // ADR 0119 §2: mirror lag, read at each mirror pass against the
        // declared ceiling (see FABRIC_MIRROR_LAG_CEILING_RECORDS for why the
        // figure is a proposal).
        p(
            Slo {
                description: "fraction of mirror-lag readings within the declared ceiling of \
                              records the mirror may trail by (ADR 0119 §2)"
                    .into(),
                ..Slo::backlog_at_most(
                    FABRIC_MIRROR_LAG_OBJECTIVE,
                    FABRIC_SERVICE,
                    FABRIC_MIRROR_LAG_CEILING_RECORDS,
                    0.99,
                    SloWindow::Hour,
                )
            },
            names::FABRIC_MIRROR_LAG_CHECKS,
            SourceRule::CounterOutcome { good: "within" },
        ),
        // The objective `qip-fabricd` has evaluated since R12-OBS-9157, from
        // the one constructor, so its ceiling is stated once.
        p(
            crate::slo::fabric_archive_backlog(),
            names::EVENT_FABRIC_ARCHIVE_BACKLOG_CHECKS,
            SourceRule::CounterOutcome { good: "within" },
        ),
        // Produces the broker refused as `schema_refused`, out of every
        // produce: a batch whose schema the stream does not carry. Other
        // refusals on the same series are not this objective's.
        p(
            Slo::availability(
                FABRIC_SCHEMA_REJECT_OBJECTIVE,
                FABRIC_SERVICE,
                0.999,
                SloWindow::Day,
            ),
            names::EVENT_FABRIC_APPEND,
            SourceRule::TotalLessLabelled {
                bad: names::EVENT_FABRIC_REFUSALS,
                label: "reason",
                values: &["schema_refused"],
            },
        ),
    ]
}
/// The reflex objectives (R12-OBS-9159), bound to the series the node and its
/// cell record. Thresholds and targets are `slo::default_slos`' declaration
/// of service `reflex`, taken by name rather than restated, so the declaration
/// and the evaluation cannot carry two different ceilings; only the service is
/// rewritten to [`EDGE_NODE_SERVICE`], because the node is the one process
/// whose registry holds these series and the deep brain would publish each as
/// permanently unmeasured.
///
/// Decision latency at p99 and p99.9 read the pass meter's histogram; venue
/// round trip, stale-book age and risk-gate latency read histograms the cell
/// records where the fact becomes known; dropped feed messages reads the
/// sequencer's delivered-or-dropped counter.
pub fn reflex_objectives() -> Vec<CriticalPath> {
    let declared = crate::slo::default_slos();
    let bind = |name: &str, source_series, rule| {
        declared
            .iter()
            .find(|slo| slo.name == name && slo.service == REFLEX_SERVICE)
            .map(|slo| CriticalPath {
                slo: Slo {
                    service: EDGE_NODE_SERVICE.to_string(),
                    ..slo.clone()
                },
                source_series,
                rule,
            })
    };
    [
        bind(
            "decision-latency-p99",
            names::EDGE_DECISION_LATENCY_MS,
            SourceRule::LatencyUnder,
        ),
        bind(
            "decision-latency-p99.9",
            names::EDGE_DECISION_LATENCY_MS,
            SourceRule::LatencyUnder,
        ),
        bind(
            "venue-round-trip-time-p99",
            names::EDGE_VENUE_ACK_LATENCY_MS,
            SourceRule::LatencyUnder,
        ),
        bind(
            "stale-book-age-max",
            names::EDGE_BOOK_AGE_MS,
            SourceRule::LatencyUnder,
        ),
        bind(
            "risk-gate-latency-p99",
            names::EDGE_RISK_GATE_LATENCY_MS,
            SourceRule::LatencyUnder,
        ),
        bind(
            "dropped-feed-messages-zero",
            names::EDGE_FEED_MESSAGES,
            SourceRule::CounterOutcome { good: "delivered" },
        ),
    ]
    // A name `default_slos` stopped declaring drops out here and is caught by
    // the test that holds all six, rather than panicking a node.
    .into_iter()
    .flatten()
    .collect()
}

/// The service name `slo::default_slos` declares the reflex objectives under.
pub const REFLEX_SERVICE: &str = "reflex";

/// The market-data-freshness objective, shared by the edge node's book-age
/// reading and the fast brain's observe-minus-event-age reading (R12-OBS-7123,
/// owner decision 12 of 2026-11-29). One constructor so the target, ceiling
/// and window cannot drift between the two processes that evaluate it.
fn market_data_freshness_path(service: &str, source_series: &'static str) -> CriticalPath {
    CriticalPath {
        slo: Slo::latency(
            "market-data-freshness",
            service,
            0.999,
            1000.0,
            SloWindow::Day,
        ),
        source_series,
        rule: SourceRule::LatencyUnder,
    }
}

/// The service name of the fast brain's evaluation of market-data freshness.
pub const FASTBRAIN_SERVICE: &str = "fastbrain";

/// The fast brain's market-data-freshness objective (R12-OBS-7123): the same
/// objective the edge node evaluates, bound to the series `qip-fastbrain`
/// records each cycle from its observe instant minus the latest tick's event
/// instant. Declared beside the edge-node path rather than in
/// `critical_path_slos`, whose fixed length a test holds; the deep brain holds
/// neither series and does not evaluate it.
pub fn fastbrain_objectives() -> Vec<CriticalPath> {
    vec![market_data_freshness_path(
        FASTBRAIN_SERVICE,
        names::FASTBRAIN_MARKET_DATA_AGE_MS,
    )]
}

/// [`fastbrain_objectives`] evaluated against one snapshot.
pub fn evaluate_fastbrain(snapshot: &Snapshot) -> Vec<SloStatus> {
    fastbrain_objectives()
        .iter()
        .map(|path| {
            let (good, total) = path.counts(snapshot);
            path.evaluate(good, total)
        })
        .collect()
}

/// Every critical path, then every service, reflex and data-plane objective, evaluated against one
/// snapshot, in catalogue order.
pub fn evaluate(snapshot: &Snapshot) -> Vec<SloStatus> {
    evaluate_where(snapshot, |_| true)
}

/// The critical paths and service objectives `keep` admits, evaluated against one snapshot, in
/// catalogue order. A process evaluates the paths whose series it records:
/// the node those of [`EDGE_NODE_SERVICE`], the deep brain the rest.
pub fn evaluate_where(snapshot: &Snapshot, keep: impl Fn(&CriticalPath) -> bool) -> Vec<SloStatus> {
    critical_path_slos()
        .iter()
        .chain(service_objectives().iter())
        .chain(reflex_objectives().iter())
        .chain(crate::data_plane::data_plane_objectives().iter())
        .filter(|path| keep(path))
        .map(|path| {
            let (good, total) = path.counts(snapshot);
            path.evaluate(good, total)
        })
        .collect()
}

/// Write each status as `qip_slo_budget_consumed{objective}` and
/// `qip_slo_observations{objective}`. The observations gauge is written for
/// every objective, including an unmeasured one at zero, so a chart shows
/// the path as unmeasured rather than leaving it absent.
pub fn record(metrics: &Metrics, statuses: &[SloStatus]) {
    for status in statuses {
        let objective = status.slo.name.as_str();
        metrics.gauge(
            names::SLO_OBSERVATIONS,
            labels([("objective", objective)]),
            status.observations as f64,
        );
        if status.is_observed() {
            metrics.gauge(
                names::SLO_BUDGET_CONSUMED,
                labels([("objective", objective)]),
                status.budget_consumed,
            );
        }
    }
}
