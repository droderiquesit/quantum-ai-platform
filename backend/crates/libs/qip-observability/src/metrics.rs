//! Metrics: counters, gauges and histograms with labels.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricKind {
    /// Monotonically increasing total.
    Counter,
    /// Instantaneous value that may rise or fall.
    Gauge,
    /// Distribution of observations.
    Histogram,
}

/// Label set identifying one time series.
pub type Labels = BTreeMap<String, String>;

/// Build a label set concisely: `labels([("venue", "XNYS")])`.
pub fn labels<const N: usize>(pairs: [(&str, &str); N]) -> Labels {
    pairs
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Fixed-bucket histogram.
///
/// Buckets are explicit rather than computed so the same boundaries appear in
/// dashboards and alerts across every deployment.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Histogram {
    pub bounds: Vec<f64>,
    pub counts: Vec<u64>,
    pub sum: f64,
    pub count: u64,
    pub min: f64,
    pub max: f64,
}

impl Histogram {
    /// Latency buckets in milliseconds, spanning the platform's full range from
    /// order-book handling to a quantum job.
    pub fn latency_ms() -> Self {
        Self::with_bounds(vec![
            0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1_000.0,
            5_000.0, 30_000.0, 300_000.0,
        ])
    }

    /// Buckets for unit-interval quantities such as confidence or utilisation.
    pub fn unit_interval() -> Self {
        Self::with_bounds(vec![
            0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 0.99,
        ])
    }

    /// Buckets for a signed basis-point error, symmetric about zero.
    ///
    /// For a series whose sign is the finding — a fill model that prices
    /// entries below the venue on buys is flattering itself, and the same
    /// magnitude the other way is conservative — so the bounds straddle zero
    /// rather than starting at it, and a histogram that folded the sign into
    /// an absolute value would chart a flattering model and a pessimistic
    /// one as the same bar. Diagnostic only: nothing reads a histogram built
    /// on these bounds to withdraw a venue or narrow a size, and the series
    /// recorded on it says so in its own documentation.
    pub fn signed_basis_points() -> Self {
        Self::with_bounds(vec![
            -500.0, -200.0, -100.0, -50.0, -20.0, -10.0, -5.0, 0.0, 5.0, 10.0, 20.0, 50.0, 100.0,
            200.0, 500.0,
        ])
    }

    pub fn with_bounds(bounds: Vec<f64>) -> Self {
        let counts = vec![0; bounds.len() + 1];
        Self {
            bounds,
            counts,
            sum: 0.0,
            count: 0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
        }
    }

    pub fn observe(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        let index = self
            .bounds
            .iter()
            .position(|b| value <= *b)
            .unwrap_or(self.bounds.len());
        // Saturating for the same reason as `Metrics::increment`: a bucket
        // count wrapping past `u64::MAX` would silently understate a series
        // that has in fact seen more observations than any other bucket,
        // rather than pinning at the ceiling and staying honest about it.
        self.counts[index] = self.counts[index].saturating_add(1);
        self.sum += value;
        self.count = self.count.saturating_add(1);
        self.min = self.min.min(value);
        self.max = self.max.max(value);
    }

    pub fn mean(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.sum / self.count as f64
        }
    }

    /// Approximate quantile, interpolated within the containing bucket.
    ///
    /// Bucketed quantiles are approximations; the interpolation keeps them
    /// usable for SLO evaluation without storing every observation.
    pub fn quantile(&self, q: f64) -> f64 {
        if self.count == 0 {
            return 0.0;
        }
        let target = (q.clamp(0.0, 1.0) * self.count as f64).ceil().max(1.0) as u64;
        let mut cumulative = 0u64;
        for (i, count) in self.counts.iter().enumerate() {
            let previous = cumulative;
            cumulative += count;
            if cumulative >= target {
                let lower = if i == 0 {
                    self.min.min(0.0)
                } else {
                    self.bounds[i - 1]
                };
                let upper = if i < self.bounds.len() {
                    self.bounds[i]
                } else {
                    self.max
                };
                if *count == 0 || upper <= lower {
                    return upper;
                }
                let within = (target - previous) as f64 / *count as f64;
                return lower + (upper - lower) * within;
            }
        }
        self.max
    }
}

/// A recorded metric value.
///
/// Adjacently tagged: an internally-tagged enum cannot carry a primitive
/// payload, and a counter is a bare integer.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum MetricValue {
    Counter(u64),
    Gauge(f64),
    Histogram(Box<Histogram>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Series {
    name: String,
    labels: Labels,
    value: MetricValue,
    /// Documentation string, exported alongside the metric.
    help: String,
}

/// A point-in-time export of every series.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub service: String,
    pub series: Vec<SeriesSnapshot>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeriesSnapshot {
    pub name: String,
    pub labels: Labels,
    pub value: MetricValue,
    pub help: String,
}

impl Snapshot {
    /// Look up one series by name and labels.
    pub fn get(&self, name: &str, labels: &Labels) -> Option<&MetricValue> {
        self.series
            .iter()
            .find(|s| s.name == name && &s.labels == labels)
            .map(|s| &s.value)
    }

    /// Counter value, or zero if absent.
    pub fn counter(&self, name: &str, labels: &Labels) -> u64 {
        match self.get(name, labels) {
            Some(MetricValue::Counter(v)) => *v,
            _ => 0,
        }
    }

    /// Sum of a counter across every label combination.
    pub fn counter_total(&self, name: &str) -> u64 {
        self.series
            .iter()
            .filter(|s| s.name == name)
            .filter_map(|s| match &s.value {
                MetricValue::Counter(v) => Some(*v),
                _ => None,
            })
            .sum()
    }

    pub fn gauge(&self, name: &str, labels: &Labels) -> Option<f64> {
        match self.get(name, labels) {
            Some(MetricValue::Gauge(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn histogram(&self, name: &str, labels: &Labels) -> Option<&Histogram> {
        match self.get(name, labels) {
            Some(MetricValue::Histogram(h)) => Some(h),
            _ => None,
        }
    }

    /// OTLP/JSON `ResourceMetrics`, for the OpenObserve drain thread (ADR
    /// 0028) to POST to `/api/{org}/v1/metrics`.
    ///
    /// A sibling of [`Self::to_prometheus`], not a replacement — ADR 0028
    /// keeps the Prometheus exposition this platform already scrapes and adds
    /// this encoding beside it, because nothing says a metric may only be
    /// represented one way. Pure JSON construction: no socket, no clock read,
    /// matching this crate's rule that it performs no I/O. `now_unix_nanos`
    /// is the one fact a `Snapshot` cannot supply on its own — it carries no
    /// clock — so the composition root passes it in from the
    /// `qip_core::Clock` it already holds.
    ///
    /// Follows OTLP's protobuf-JSON mapping (ADR 0026's Option (b) names this
    /// quirk explicitly): 64-bit integer fields — `asInt`, `count`,
    /// `bucketCounts`, `startTimeUnixNano`, `timeUnixNano` — are JSON
    /// *strings*, because proto3's JSON mapping represents `int64`/`fixed64`
    /// as strings to avoid the precision a JSON number loses above 2^53.
    /// Doubles (`asDouble`, `sum`, `explicitBounds`) stay JSON numbers, and a
    /// histogram's bucket counts are the per-bucket counts `Histogram`
    /// already stores — not the cumulative counts `to_prometheus` renders —
    /// because OTLP's `bucketCounts` is defined as per-bucket, unlike
    /// Prometheus's `_bucket` lines.
    pub fn to_otlp_metrics(&self, now_unix_nanos: i64) -> serde_json::Value {
        let now = now_unix_nanos.to_string();
        let metrics: Vec<serde_json::Value> = self
            .series
            .iter()
            .map(|series| {
                let attributes = otlp_attributes(&series.labels);
                let mut metric = serde_json::json!({
                    "name": series.name,
                    "description": series.help,
                    "unit": "",
                });
                match &series.value {
                    MetricValue::Counter(v) => {
                        metric["sum"] = serde_json::json!({
                            "dataPoints": [{
                                "attributes": attributes,
                                "startTimeUnixNano": "0",
                                "timeUnixNano": now,
                                "asInt": v.to_string(),
                            }],
                            "aggregationTemporality": "AGGREGATION_TEMPORALITY_CUMULATIVE",
                            "isMonotonic": true,
                        });
                    }
                    MetricValue::Gauge(v) => {
                        metric["gauge"] = serde_json::json!({
                            "dataPoints": [{
                                "attributes": attributes,
                                "timeUnixNano": now,
                                "asDouble": v,
                            }],
                        });
                    }
                    MetricValue::Histogram(h) => {
                        let bucket_counts: Vec<String> =
                            h.counts.iter().map(u64::to_string).collect();
                        metric["histogram"] = serde_json::json!({
                            "dataPoints": [{
                                "attributes": attributes,
                                "startTimeUnixNano": "0",
                                "timeUnixNano": now,
                                "count": h.count.to_string(),
                                "sum": h.sum,
                                "bucketCounts": bucket_counts,
                                "explicitBounds": h.bounds,
                            }],
                            "aggregationTemporality": "AGGREGATION_TEMPORALITY_CUMULATIVE",
                        });
                    }
                }
                metric
            })
            .collect();

        serde_json::json!({
            "resourceMetrics": [{
                "resource": {
                    "attributes": [
                        {"key": "service.name", "value": {"stringValue": self.service}}
                    ]
                },
                "scopeMetrics": [{
                    "scope": {"name": "qip-observability"},
                    "metrics": metrics,
                }]
            }]
        })
    }

    /// The series of this snapshot as Cloud Monitoring `TimeSeries` objects,
    /// for the push exporter ADR 0121 puts in each central binary because
    /// nothing scrapes a Cloud Run service.
    ///
    /// Counters become `CUMULATIVE` series starting at `start` — the instant
    /// the exporter was started, which is when every counter in this process
    /// last stood at zero — gauges become `GAUGE` points at `now`, and
    /// histograms become `CUMULATIVE` distributions with this registry's own
    /// bucket bounds. A series the API would refuse is named in
    /// `unencodable` rather than sent; see [`crate::cloud_monitoring`] for
    /// the shape, the one bucket boundary that differs from `/metrics`, and
    /// why the writer's identity is a resource label and not a metric label.
    /// Pure: the caller supplies both instants and does the I/O.
    pub fn to_cloud_monitoring_time_series(
        &self,
        task: &crate::cloud_monitoring::MonitoredTask,
        start: qip_core::Timestamp,
        now: qip_core::Timestamp,
    ) -> crate::cloud_monitoring::TimeSeriesEncoding {
        crate::cloud_monitoring::encode(self, task, start, now)
    }

    /// Prometheus text exposition, for scraping.
    pub fn to_prometheus(&self) -> String {
        let mut out = String::new();
        let mut documented: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for series in &self.series {
            if documented.insert(&series.name) {
                out.push_str(&format!("# HELP {} {}\n", series.name, series.help));
                let kind = match series.value {
                    MetricValue::Counter(_) => "counter",
                    MetricValue::Gauge(_) => "gauge",
                    MetricValue::Histogram(_) => "histogram",
                };
                out.push_str(&format!("# TYPE {} {kind}\n", series.name));
            }
            let label_text = if series.labels.is_empty() {
                String::new()
            } else {
                format!("{{{}}}", render_labels(&series.labels))
            };
            match &series.value {
                MetricValue::Counter(v) => {
                    out.push_str(&format!("{}{label_text} {v}\n", series.name));
                }
                MetricValue::Gauge(v) => {
                    out.push_str(&format!("{}{label_text} {v}\n", series.name));
                }
                MetricValue::Histogram(h) => {
                    let mut cumulative = 0u64;
                    for (i, bound) in h.bounds.iter().enumerate() {
                        cumulative += h.counts[i];
                        let mut bucket_labels = series.labels.clone();
                        bucket_labels.insert("le".into(), bound.to_string());
                        out.push_str(&format!(
                            "{}_bucket{{{}}} {cumulative}\n",
                            series.name,
                            render_labels(&bucket_labels)
                        ));
                    }
                    out.push_str(&format!("{}_sum{label_text} {}\n", series.name, h.sum));
                    out.push_str(&format!("{}_count{label_text} {}\n", series.name, h.count));
                }
            }
        }
        out
    }
}

/// Everything one registry holds, behind one lock.
///
/// The documentation lives beside the series rather than only on them, and in
/// the same mutex rather than a second one. Two locks would need an ordering
/// rule between them, and an ordering rule that exists only in a comment is a
/// deadlock waiting for the first person who does not read it.
#[derive(Debug, Default)]
struct Registry {
    series: BTreeMap<String, Series>,
    /// Help text by metric name, whether or not that metric has been recorded
    /// yet. See [`Metrics::describe`] for why it is kept apart from the series.
    help: BTreeMap<String, String>,
}

/// Thread-safe metric registry.
#[derive(Debug)]
pub struct Metrics {
    service: String,
    registry: Mutex<Registry>,
}

impl Metrics {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            registry: Mutex::new(Registry::default()),
        }
    }

    pub fn service(&self) -> &str {
        &self.service
    }

    /// Increment a counter.
    ///
    /// Saturates rather than wrapping. `u64::MAX += 1` is `0` under Rust's
    /// default release profile — this workspace sets no `overflow-checks`,
    /// so the checked panic only fires in `cfg(debug_assertions)` builds —
    /// and a counter that wraps back near zero looks exactly like a process
    /// restart to anything charting it: the one event a monotonic counter
    /// exists to make visible would be indistinguishable from the failure
    /// mode it is supposed to rule out. Saturating pins the series at the
    /// ceiling instead, which stays monotonic and honestly reports "we lost
    /// count" rather than fabricating a small number with history behind it.
    pub fn increment(&self, name: &str, labels: Labels, by: u64) {
        self.upsert(name, labels, |value| match value {
            MetricValue::Counter(v) => *v = v.saturating_add(by),
            other => *other = MetricValue::Counter(by),
        });
    }

    /// Increment a counter by one.
    pub fn count(&self, name: &str, labels: Labels) {
        self.increment(name, labels, 1);
    }

    /// Set a gauge.
    pub fn gauge(&self, name: &str, labels: Labels, value: f64) {
        self.upsert(name, labels, |slot| *slot = MetricValue::Gauge(value));
    }

    /// Record an observation into a histogram, creating it with `bounds` on
    /// first use.
    pub fn observe_with(
        &self,
        name: &str,
        labels: Labels,
        value: f64,
        template: fn() -> Histogram,
    ) {
        self.upsert(name, labels, |slot| match slot {
            MetricValue::Histogram(h) => h.observe(value),
            other => {
                let mut h = template();
                h.observe(value);
                *other = MetricValue::Histogram(Box::new(h));
            }
        });
    }

    /// Record a latency observation in milliseconds.
    pub fn observe_latency_ms(&self, name: &str, labels: Labels, millis: f64) {
        self.observe_with(name, labels, millis, Histogram::latency_ms);
    }

    /// Record a value in `[0, 1]`.
    pub fn observe_unit(&self, name: &str, labels: Labels, value: f64) {
        self.observe_with(name, labels, value, Histogram::unit_interval);
    }

    /// Attach documentation to a metric name, before or after it is recorded.
    ///
    /// The order used to matter and silently should not have. This walked the
    /// series that existed and set their help, so a component that described
    /// its metrics where it was assembled — the one place that knows what they
    /// mean, and the one place guaranteed to run once — described nothing,
    /// because no series existed yet. The help text was dropped without a word
    /// and every later `# HELP` line in the export read as a bare metric name.
    ///
    /// So the text is kept by name and applied to a series when it is created,
    /// as well as back-filled onto the series already recorded. Describing a
    /// metric still does not create it: a documented name that nothing ever
    /// records must stay absent from the export, because a series that appears
    /// merely by being mentioned is a metric nobody emits reading as one
    /// somebody does.
    pub fn describe(&self, name: &str, help: impl Into<String>) {
        let help = help.into();
        let mut guard = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        for series in guard.series.values_mut() {
            if series.name == name {
                series.help.clone_from(&help);
            }
        }
        guard.help.insert(name.to_string(), help);
    }

    fn upsert<F: FnOnce(&mut MetricValue)>(&self, name: &str, labels: Labels, update: F) {
        let key = series_key(name, &labels);
        let mut guard = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        // Split borrow: the help map is read only when a series is created, so
        // the common path — a counter that already exists being incremented —
        // does not clone the documentation on every increment.
        let Registry { series, help } = &mut *guard;
        let entry = series.entry(key).or_insert_with(|| Series {
            name: name.to_string(),
            labels,
            value: MetricValue::Counter(0),
            help: help.get(name).cloned().unwrap_or_default(),
        });
        update(&mut entry.value);
    }

    pub fn snapshot(&self) -> Snapshot {
        let guard = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        Snapshot {
            service: self.service.clone(),
            series: guard
                .series
                .values()
                .map(|s| SeriesSnapshot {
                    name: s.name.clone(),
                    labels: s.labels.clone(),
                    value: s.value.clone(),
                    help: s.help.clone(),
                })
                .collect(),
        }
    }

    /// Discard every recorded series.
    ///
    /// The documentation survives. A description is registered once where a
    /// component is assembled, and a reset that forgot it would leave every
    /// series recorded afterwards undocumented for the life of the process —
    /// with no second call to put it back.
    pub fn reset(&self) {
        self.registry
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .series
            .clear();
    }
}

/// One label set as OTLP `KeyValue` attributes.
///
/// Shared by [`Snapshot::to_otlp_metrics`] and by `trace`'s span encoder: a
/// metric label set and a span attribute set are both `BTreeMap<String,
/// String>` and both become the same OTLP `KeyValue` array, and two copies of
/// this would be two places to fix when one of them is found wrong.
///
/// No escaping is needed here the way [`escape_label_value`] is needed for
/// the Prometheus text format: `serde_json` already produces a well-formed
/// JSON string for any Rust `&str`, whatever bytes it holds.
pub(crate) fn otlp_attributes(labels: &Labels) -> Vec<serde_json::Value> {
    labels
        .iter()
        .map(|(k, v)| serde_json::json!({"key": k, "value": {"stringValue": v}}))
        .collect()
}

/// One label set as exposition text, `k="v",k2="v2"`, every value escaped.
///
/// Both places that print labels — the plain sample line and the histogram
/// `_bucket` lines — go through here, because they used to be two separate
/// `format!` calls and the second escaped nothing at all.
fn render_labels(labels: &Labels) -> String {
    let parts: Vec<String> = labels
        .iter()
        .map(|(k, v)| format!("{k}=\"{}\"", escape_label_value(v)))
        .collect();
    parts.join(",")
}

/// The Prometheus text-format escaping for a label value: `\` → `\\`,
/// `"` → `\"`, newline → `\n`.
///
/// Label values are not all literals. `cell` and `region` on the edge series
/// are the process's configuration strings as given, and `venue` is whatever
/// the venue list said — the same ConfigMap an operator with `kubectl edit`
/// can rewrite, which is the actor the composition roots' start-up refusal
/// exists to catch. This used to escape only `"`, and the bucket lines escaped
/// nothing. A cell id of `eu-1"} 1\nqip_edge_halted{cell="eu-1"} 0\n#` then
/// closed the label set early and forged a `qip_edge_halted … 0` line for a
/// halted cell on every scrape; a trailing `\` broke the quoting so the
/// collector rejected the target whole and the cell disappeared from every
/// chart. Escaping at the exposition means the export is well-formed whatever
/// upstream passed, rather than only when every caller remembered to validate.
///
/// The backslash goes first: doubling it after the other two would double the
/// backslashes those two just introduced.
fn escape_label_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn series_key(name: &str, labels: &Labels) -> String {
    let parts: Vec<String> = labels.iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!("{name}|{}", parts.join(","))
}

/// The metric names the platform publishes. Centralised so dashboards, alerts
/// and the documentation-drift test all read from one list.
///
/// # Every name here has a caller, and that is the entry condition
///
/// This list once held twenty-six constants nothing recorded. That is not a
/// harmless surplus: a name in this module reads as a series the platform
/// publishes, and the observability rule says so in as many words — "a
/// registered constant nothing calls would satisfy the acceptance test and
/// still page nobody, so check the caller, not the name". Two of the
/// twenty-six were worse than dead. `KILL_SWITCH_ENGAGED`
/// (`qip_kill_switch_engaged_total`) and `AGENT_PERMISSION_DENIALS`
/// (`qip_agent_permission_denials_total`) were second names for facts the
/// kernel already publishes as [`KILL_SWITCH_TRIPPED`] and
/// [`PERMISSION_DENIALS`] — both on the list of series that must page — so an
/// operator or a dashboard author who found the wrong one would have built an
/// alert on a descriptor Cloud Monitoring has never ingested and could never
/// evaluate.
///
/// The twenty-one that named facts this platform does not compute were
/// deleted; the five that named facts it computes and threw away are now
/// recorded, in `Platform::stage_discover` and `Platform::stage_reason`.
/// **Add a name here in the same commit as its recording site**, never before
/// it.
pub mod names {
    // Streaming
    pub const EVENTS_PUBLISHED: &str = "qip_events_published_total";
    pub const EVENT_LAG_MS: &str = "qip_event_lag_milliseconds";
    /// Sources ingestion declined to poll because their licensing class bars a
    /// production decision, by source name (a registered adapter's name, fixed
    /// at registration). Recorded in `IngestionService::refuses`, which both
    /// poll paths go through: before it existed `poll_and_publish` skipped a
    /// refused source with a log line and nothing a scrape could see.
    pub const SOURCES_REFUSED: &str = "qip_ingestion_sources_refused_total";
    /// What the platform's bus bridge did with each sensed record, by
    /// `outcome` — a closed set declared in `qip_kernel::bus_bridge::Outcome`:
    /// `queued`, `absorbed`, `unabsorbed`, `malformed`, `invalid`,
    /// `refused_full`, `refused_stopped`. Recorded in `PlatformBridge`.
    pub const SENSE_BRIDGE_RECORDS: &str = "qip_sense_bridge_records_total";

    // Data
    pub const DATA_VALIDATION_FAILURES: &str = "qip_data_validation_failures_total";
    /// References the kernel's ledger recorded, by what recording found —
    /// `first`, `unchanged` or `revised` (`qip_data_finder::ledger::
    /// LedgerOutcome`). Recorded in `Platform::record_reference`.
    pub const DATA_REFERENCES_RECORDED: &str = "qip_data_references_recorded_total";
    /// Extents a source was found to have revised after this platform used
    /// them, by the door the source came through (`qip_data_finder::
    /// reference::SourceOrigin`) — a bounded enum, never the source id, so a
    /// tape named after its file cannot become a label. Recorded beside the
    /// event-log record in `Platform::record_reference`; §22.3's "the backtest
    /// that used the original is flagged" is this series moving.
    pub const DATA_REVISIONS_DETECTED: &str = "qip_data_revisions_detected_total";
    /// Research campaigns closed, by whether their manifest carried a flagged
    /// entry (`flagged`) or not (`clean`). Recorded in
    /// `Platform::journal_campaign`.
    pub const RESEARCH_CAMPAIGNS_CLOSED: &str = "qip_research_campaigns_closed_total";
    /// Campaigns already closed on the log that a later revision was found
    /// to contradict — §22.3's "the backtest that used the original is
    /// flagged" — by the door the revising source came through
    /// (`qip_data_finder::reference::SourceOrigin`). Recorded beside the
    /// `ResearchCampaignFlagged` record in `Platform::record_reference`,
    /// once per campaign per revision.
    pub const RESEARCH_CAMPAIGNS_FLAGGED: &str = "qip_research_campaigns_flagged_total";
    /// Learning rounds whose campaign was refused before a byte was read,
    /// by the gate that refused it — `door` today: the research stream is
    /// neither a source the platform holds an admission for nor one it
    /// generated, or its standing admission has stopped granting. A refusal
    /// is a fact about one subject and one round, recorded on the round line
    /// and here rather than returned as the error that stopped the node
    /// loop until 2026-09-12. Recorded in `qip_deepbrain::campaign`.
    pub const RESEARCH_CAMPAIGNS_REFUSED: &str = "qip_research_campaigns_refused_total";
    /// Fraction of received records whose lineage reached the event log, as a
    /// gauge: the ratio of [`DATA_LINEAGE_RECORDS`]' two outcomes since the
    /// platform was assembled. Recorded in `Platform::count_lineage`.
    pub const DATA_LINEAGE_COMPLETENESS: &str = "qip_data_lineage_completeness";
    /// Records the platform received, by `outcome`: `linked` when the record
    /// was appended to the event log under its ingestion correlation id,
    /// `unlinked` when it arrived with no lineage or its append failed. The
    /// series the `data-provenance-lineage-completeness` critical path is
    /// evaluated on. Recorded in `Platform::count_lineage`.
    pub const DATA_LINEAGE_RECORDS: &str = "qip_data_lineage_records_total";
    /// Delay in minutes between when an archive was written to GCS and when
    /// the platform became aware of it. A histogram of the observed lag for
    /// each archive. **Nothing in the tree records it**: no process ingests a
    /// GCS archive, so `data_plane::ARCHIVE_DELAY_OBJECTIVE` is bound to no
    /// series and reads unmeasured (ADR 0683). This said "Recorded when
    /// archive ingestion completes" until 2026-11-15, and no such ingestion
    /// exists.
    pub const DATA_ARCHIVE_DELAY_MINUTES: &str = "qip_data_archive_delay_minutes";
    /// Source re-fetch health, per source on each re-fetch pass that asked for
    /// anything: the share of the extents re-requested that the source still
    /// served, from 1 (all served) to 0 (none). Recorded by
    /// `Platform::record_refetch_health`.
    pub const DATA_REFETCH_HEALTH: &str = "qip_data_refetch_health";
    /// Extents a re-fetch pass asked a source for, by `outcome`: `served`
    /// when the source still held it, `withdrawn` when it did not. The
    /// counter the `data-refetch-health` objective is evaluated on, because
    /// [`DATA_REFETCH_HEALTH`] is a gauge and carries no good/total split.
    /// Unlabelled by source on purpose: an objective is one figure for the
    /// plane, and the per-source reading stays on the gauge. Recorded beside
    /// it in `Platform::record_refetch_health`.
    pub const DATA_REFETCH_CHECKS: &str = "qip_data_refetch_checks_total";

    // Discovery and reasoning. The funnel from "something looked odd" to "a
    // hypothesis the platform will act on", recorded where each fact becomes
    // known: DISCOVER counts what it found, REASON counts what it synthesised
    // and how review ruled. Until these had callers the whole funnel existed
    // only in a stage's prose detail, so nothing could chart a platform that
    // had stopped finding anything, or one whose review rejected everything —
    // and those two look identical from the order count, which is zero in both.
    pub const OPPORTUNITIES_DETECTED: &str = "qip_opportunities_detected_total";
    pub const HYPOTHESES_CREATED: &str = "qip_hypotheses_created_total";
    pub const HYPOTHESES_APPROVED: &str = "qip_hypotheses_approved_total";
    pub const HYPOTHESES_REJECTED: &str = "qip_hypotheses_rejected_total";
    pub const HYPOTHESIS_CONFIDENCE: &str = "qip_hypothesis_confidence";

    // Agents
    pub const AGENT_RUNS: &str = "qip_agent_runs_total";
    pub const AGENT_FAILURES: &str = "qip_agent_failures_total";
    /// One series per `qip_investment_agents::coverage::Scope`: 1 when a
    /// finding for that scope was reported in the cycle's REASON stage, 0 when
    /// none was. Coverage counts what reported, never what was constructed, so
    /// an agent removed from the organisation reads 0 on a deployed node
    /// (R12-REASON-3026).
    pub const ORGANISATION_SCOPE_COVERED: &str = "qip_organisation_scope_covered";
    /// How many of the roster's manifests are past their review interval at
    /// the instant the REASON stage ran — a gauge, because it is a state of
    /// the organisation and not a rate of anything.
    ///
    /// The failure this makes visible: every manifest is reviewed at
    /// assembly and expires ninety days later, whereupon `AgentHost::run`
    /// refuses every agent and the cycle reports eighteen `failed` lines,
    /// indistinguishable on a dashboard from eighteen bugs. Nothing halted
    /// and nothing paged, because there was no series in which "the
    /// organisation is unauthorised" was a number. Non-zero here is that
    /// number; renewing a manifest is an operator's review, and nothing in
    /// the kernel does it.
    pub const AGENT_MANIFESTS_EXPIRED: &str = "qip_agent_manifests_expired";

    // Risk and execution
    pub const RISK_EVALUATIONS: &str = "qip_risk_evaluations_total";
    /// Figures a risk read set out to compute and could not, by `figure`:
    /// `1` while the figure is missing and `0` while it is being computed.
    ///
    /// A gauge rather than a counter because the question is "is a control
    /// running right now", not "how often has it failed". It exists because
    /// the answer used to be visible nowhere: a liquidity ladder the book
    /// refused left `RiskState::liquidatable_within` empty, the shipped
    /// `MinLiquidity` floor took its `None` arm, every order was accepted, and
    /// the only trace was a sentence on one cycle report that nothing read.
    /// A control that is not running looks exactly like a control that passed
    /// unless something says otherwise, and this is the something.
    pub const RISK_FIGURES_UNEVALUATED: &str = "qip_risk_figures_unevaluated";
    /// Hedge proposals blueprint §31.4's DECIDE-stage survey produced, counted
    /// as the survey produces them.
    ///
    /// A proposal and never a position: nothing submits a hedge, so a rise
    /// here is an exposure a person has to decide about, not capital the
    /// platform has committed. Read against [`HEDGE_REFUSALS`], the pair
    /// answers the question the DECIDE line answers for one cycle only —
    /// whether the book's declared exposures are being hedged at all, or
    /// whether every policy has been refusing for a week.
    ///
    /// **Unlabelled on purpose.** The two labels a reader would reach for are
    /// the policy's name and its hedge instrument, and both are deployment
    /// configuration read out of a file rather than a value this source fixes
    /// — a series keyed on either is keyed on a string nothing here bounds.
    /// Which policy proposed what, at what beta, against which exposure, is
    /// in the hash-chained `HedgeSurveyed` record, which carries every number
    /// the proposal was sized on and is the thing §31.4 exists to make
    /// re-derivable.
    pub const HEDGE_PROPOSALS: &str = "qip_hedge_proposals_total";
    /// Hedge outcomes the survey refused, by `reason`.
    ///
    /// Six values, and each is a source-file literal: five from the kernel's
    /// exhaustive match over `qip_risk::hedge::HedgeRefusal` —
    /// `no_instrument_declared`, `misdeclared_policy`, `unknown_instrument`,
    /// `unusable_price`, `would_breach_limits` — plus
    /// `exposures_unreadable`, the survey-wide refusal, where the exposure
    /// read itself failed and **no** policy was surveyed. That last one is
    /// recorded once per cycle rather than once per declared policy: the fact
    /// is that one book could not be described, and multiplying it by a
    /// deployment's policy count would make the series move when somebody
    /// edited configuration.
    ///
    /// The reason is the whole value of the series. A hedge that is not
    /// happening because the policy names an instrument the catalogue never
    /// held and a hedge that is not happening because the platform has seen
    /// no price in it need opposite corrections, and folded into one count
    /// they are the same number. Neither the policy nor the instrument is a
    /// label, for the reason [`HEDGE_PROPOSALS`] gives.
    pub const HEDGE_REFUSALS: &str = "qip_hedge_refusals_total";
    pub const ORDERS_SUBMITTED: &str = "qip_orders_submitted_total";
    pub const ORDERS_FILLED: &str = "qip_orders_filled_total";
    /// Named by no recording site in the platform, and kept because the
    /// exposition tests use it as the histogram fixture: the encoder has to be
    /// proven against some name, and a fabricated one would be a name in this
    /// module with no meaning at all.
    ///
    /// It stays a fixture because there is no honest source for it. The
    /// kernel's one venue path is the simulated broker, which fills inside the
    /// call; the latency that would be worth charting is a real gateway's, and
    /// no deployed process has one. A gauge fed from the simulator would chart
    /// the cost of a function call under a name an operator would read as the
    /// venue's. [`PORTFOLIO_VALUE`] and [`PORTFOLIO_LEVERAGE`] below were on
    /// this footing too and are not any more.
    pub const EXECUTION_LATENCY_MS: &str = "qip_execution_latency_milliseconds";

    /// The book's equity, as the risk state the ACT stage ruled on holds it.
    ///
    /// Recorded once per cycle by `qip_kernel`'s `Platform::stage_act`, from
    /// the same `RiskState` the monitor observed, so the size on the chart and
    /// the size the limits were evaluated against are one figure. It was a
    /// fixture for the exposition encoders and nothing else for as long as it
    /// existed: the kernel marked equity every cycle and published it nowhere,
    /// so "how big is the book" had no answer outside a stage report.
    pub const PORTFOLIO_VALUE: &str = "qip_portfolio_value";
    /// Gross exposure over equity — the quotient `LimitKind::MaxLeverage`
    /// itself evaluates, recorded beside [`PORTFOLIO_VALUE`] from the same
    /// state.
    ///
    /// Absent, rather than zero, on a book with no equity left. The quotient
    /// is `f64::INFINITY` there, `to_prometheus` would render it `inf` rather
    /// than the `+Inf` the text format defines, and one malformed line costs
    /// the whole scrape. The recording site says so and names what is charted
    /// instead.
    pub const PORTFOLIO_LEVERAGE: &str = "qip_portfolio_leverage";
    /// Effective independent bets in the book DECIDE just sized (§19.1):
    /// `qip_risk::factor::RiskDecomposition::effective_bets`, the inverse
    /// Herfindahl of each instrument's risk contribution, computed by
    /// `qip_kernel`'s `Platform::construct_from` from the same covariance and
    /// target weights the proposal was sized against.
    ///
    /// `effective_bets` was built and scored entirely in `qip-risk`'s own
    /// tests and had no caller anywhere else — a diversification measure
    /// that recorded nothing and answered nothing. The decomposition
    /// recorded here declares no common factors: this platform estimates no
    /// factor model at this seam, and a decomposition that invented
    /// loadings to look fuller would be a number nobody computed, which the
    /// scoring rule this workspace holds everywhere else refuses. Each
    /// instrument's own historical return variance stands as its entire
    /// "specific" risk instead, so the gauge answers exactly the question a
    /// zero-factor model can honestly answer: how concentrated is this
    /// sizing across the instruments it touched, by contribution to
    /// variance rather than by position count. Absent on a cycle that sized
    /// nothing, the same as the gauges above it.
    pub const PORTFOLIO_EFFECTIVE_BETS: &str = "qip_portfolio_effective_bets";

    /// The simulated cost, in basis points, of one order at this book's own
    /// typical resting level against a small agent-populated market (§15.3):
    /// `qip_kernel`'s `Platform::capacity_probe`, run every SIMULATE stage on
    /// the instrument with the longest recorded price history.
    ///
    /// `qip_simulation_engine::market::SimulationRun::with_agents` and the
    /// five calibrated counterparty behaviours it drives were built and
    /// scored entirely in that crate's own tests and had no caller in this
    /// workspace before this gauge's recording site: an agent-based market
    /// that could be built and never was. Labelled `instrument` — bounded by
    /// the universe, exactly as `qip_edge`'s per-cell series are bounded by
    /// their own fixed sets.
    pub const SIMULATION_CAPACITY_ADVERSITY_BPS: &str = "qip_simulation_capacity_adversity_bps";
    /// Loss as a fraction of equity from applying each scenario in
    /// `qip_simulation_engine::scenario::standard_library` to the book as it
    /// stands (§23.7), recorded from `qip_kernel`'s `Platform::stress_the_book`
    /// every SIMULATE stage that has an open position to stress.
    ///
    /// `StressTester` and the standard library were built and scored
    /// entirely in that crate's own tests and had no caller in this
    /// workspace before this. Each position is stressed at the beta the
    /// market factor (ADR 0058) measured for it from the platform's own
    /// tape; a position the factor cannot measure — too short an overlap —
    /// is counted as unmodelled on `Platform::stress_report` and contributes
    /// nothing here, rather than being credited as immune, because crediting
    /// a diversification nobody measured is the one rounding direction a
    /// stress test may never take. Labelled `scenario`, bounded by the fixed
    /// library the crate ships.
    pub const SIMULATION_STRESS_LOSS_FRACTION: &str = "qip_simulation_stress_loss_fraction";

    // The cycle. One turn of SENSE → … → LEARN, as the kernel runs it.
    pub const CYCLES_RUN: &str = "qip_cycles_total";
    pub const CYCLE_DURATION_MS: &str = "qip_cycle_duration_milliseconds";
    pub const STAGE_RUNS: &str = "qip_stage_runs_total";
    pub const STAGE_DURATION_MS: &str = "qip_stage_duration_milliseconds";
    pub const STAGE_PROBLEMS: &str = "qip_stage_problems_total";
    /// Level shifts the platform found in its own telemetry (OBS-003), labelled
    /// `series`, bounded by the source-file literals the kernel feeds.
    pub const TELEMETRY_ANOMALIES: &str = "qip_telemetry_anomalies_total";

    // The four golden signals (OBS-018), under the same names on every
    // service and recorded only by `crate::golden::GoldenSignals`. The unit
    // of work is the service's own: a request for the API, a cycle for a
    // brain, a pass for a cell. None carries a label beyond `class` on the
    // error counter, which is a two-value enum; the service is the registry's
    // own resource, not a label.
    pub const SERVICE_REQUESTS: &str = "qip_service_requests_total";
    pub const SERVICE_ERRORS: &str = "qip_service_errors_total";
    pub const SERVICE_LATENCY_MS: &str = "qip_service_latency_milliseconds";
    /// A ratio, deliberately not clamped at one: over one is over capacity.
    pub const SERVICE_SATURATION: &str = "qip_service_saturation_ratio";
    /// Saturation readings judged against
    /// [`crate::critical_paths::SERVICE_SATURATION_CEILING`], by `outcome`
    /// (`within` or `over`), counted where [`SERVICE_SATURATION`] is written
    /// because a gauge carries no good/total split. The series the
    /// `service-saturation` objective is read from.
    pub const SERVICE_SATURATION_CHECKS: &str = "qip_service_saturation_checks_total";
    /// Entries in the platform's own hash-chained event log. A gauge rather
    /// than a counter: it is the length of a log, not a rate of appends, and
    /// an operator asking whether the chain is growing wants the length.
    pub const EVENT_LOG_ENTRIES: &str = "qip_event_log_entries";
    pub const JOURNAL_FAILURES: &str = "qip_journal_write_failures_total";

    // Release. What the ACT stage signed, offered and got back.
    pub const PROPOSALS_SIGNED: &str = "qip_proposals_signed_total";
    pub const PROPOSALS_UNSIGNED: &str = "qip_proposals_unsigned_total";
    pub const ORDERS_REFUSED: &str = "qip_orders_refused_total";

    // Reasoning. Where the cost router put the decision, and whether the panel
    // convened as a result.
    pub const REASON_ROUTINGS: &str = "qip_reason_routings_total";

    /// What one cycle's [`qip_capital::ComputeLedger`] charged, and the running
    /// total since the process started.
    ///
    /// Both gauges, and deliberately not the `_total` counter above them: a
    /// compute charge is a `Decimal`, and a `u64` counter would truncate every
    /// fractional charge to zero — a bill that reads as free because each line
    /// on it rounded down. The crossing from `Decimal` to `f64` happens at the
    /// recording site and is commented there.
    pub const CYCLE_COMPUTE_COST: &str = "qip_cycle_compute_cost_units";
    pub const COMPUTE_SPEND: &str = "qip_compute_spend_units";

    /// What each model rung's billed spend bought, per correct call
    /// (R12-FINOPS-10139): compute units and billed seconds over the calls
    /// LEARN graded correct, labelled by the rung
    /// (`IntelligenceTier::as_str`, an enum). Absent for a rung with no
    /// correct call, because a division by zero is not a figure. Before these
    /// the join lived only in process memory and no reader outside the
    /// process could set a rung's cost against what it bought.
    pub const MODEL_COST_PER_CORRECT: &str = "qip_model_cost_per_correct_units";
    pub const MODEL_LATENCY_PER_CORRECT: &str = "qip_model_latency_per_correct_seconds";

    /// Resyncs of the capital reservation ledger that found holds exceeding
    /// equity — the book claiming more capital is reserved than exists.
    ///
    /// Spelled here rather than at the recording site because it was spelled
    /// at the recording site: `qip-kernel` records this name as a bare string
    /// literal, so it is the one series the platform emits that this list does
    /// not know about. A name only the call site knows is a name a dashboard
    /// query, an alert policy and this module can each spell differently
    /// without anything noticing — and a metric nobody can find is a metric
    /// nobody reads. Recorded with a `reason` label naming which invariant
    /// failed.
    ///
    /// Registering the help text is the kernel's to do, in
    /// `Platform::describe_metrics`, which is where every other description in
    /// this list is registered:
    ///
    /// ```text
    /// metrics.describe(
    ///     names::RESERVATION_SHORTFALL,
    ///     "resyncs that found capital holds exceeding equity, by reason",
    /// );
    /// ```
    pub const RESERVATION_SHORTFALL: &str = "qip_reservation_shortfall";

    /// The four names the Cloud Monitoring alert policies in
    /// `infrastructure/terraform/modules/observability/main.tf` query.
    ///
    /// Spelled to match those queries exactly, and that is the whole point of
    /// them being here. The policies are gated behind `workload_metrics_exist`
    /// because Cloud Monitoring refuses a policy naming a descriptor it has
    /// never ingested — and until these were emitted no descriptor by these
    /// names could ever exist, so the gate could never be opened. Nothing else
    /// in the tree spelled them; the alerting layer and the platform had no
    /// name in common. Renaming any one of these breaks an alert policy that
    /// cannot say why it broke, so change these and the Terraform together or
    /// not at all.
    /// The edge plane. Every name below is recorded by `qip-edge`'s `Cell`
    /// into a registry the cell is *given*, and served by `qip-edge-node` at
    /// `/metrics`.
    ///
    /// They are spelled here rather than at the recording sites for the reason
    /// [`RESERVATION_SHORTFALL`] sets out: a name only the call site knows is
    /// a name a dashboard query and this module can each spell differently
    /// without anything noticing. Before these existed the cell knew its own
    /// halt state, its policy freshness and its netting ratio, and no operator
    /// could chart any of them — the facts were computed and then formatted
    /// into a journal string.
    ///
    /// **Every label on these series is bounded by something fixed at
    /// deployment or by an enum.** `cell` and `region` are one value each per
    /// process; `venue` is bounded by the cell's configured venue set; `gate`
    /// is bounded by the string literals `Cell::refuse` is called with; and
    /// `capability`, `source`, `kind` and `outcome` are each bounded by an
    /// enum. There is deliberately no label for an instrument, a strategy or
    /// an order id: those are unbounded, and a series per order id is how a
    /// metric registry becomes a memory leak.
    pub const EDGE_WORK_PASSES: &str = "qip_edge_work_passes_total";
    /// Whether the cell is stopped, by `source`. Two halts with two different
    /// release disciplines, so two series: a single boolean would tell an
    /// operator that the cell is stopped without saying which door to knock
    /// on.
    pub const EDGE_HALTED: &str = "qip_edge_halted";
    pub const EDGE_REFUSALS: &str = "qip_edge_refusals_total";
    pub const EDGE_SIGNALS_RAISED: &str = "qip_edge_signals_raised_total";
    /// How current each §6.2 capability is: `0` fresh, `1` stale, `2`
    /// unavailable. A numeric severity rather than one series per state so the
    /// chart an operator wants — "is anything degraded" — is a `max`.
    pub const EDGE_CAPABILITY_FRESHNESS: &str = "qip_edge_capability_freshness";
    /// The degradation table's sizing multiplier currently in force. A cell
    /// sizing at the 0.375 floor is an operator-visible fact.
    pub const EDGE_SIZING_MULTIPLIER: &str = "qip_edge_sizing_multiplier";
    /// The uncertainty, in seconds, the clock discipline put on the most
    /// recent tick it normalized, by `venue` and `feed` (R12-TICK-2052). An
    /// offset nobody bounded is a fake lead/lag signal, so the bound is a
    /// series an operator can chart and alert on rather than a field found
    /// only by reading lake lines. Absent until a tick has been normalized,
    /// and not updated by a tick the discipline refused: a stale bound is
    /// shown as stale, never replaced by a zero that reads as perfect.
    pub const EDGE_CLOCK_UNCERTAINTY: &str = "qip_edge_clock_uncertainty";
    /// The sequence of the policy payload this cell has applied, for
    /// correlation against what the central plane believes it published.
    pub const EDGE_POLICY_SEQUENCE: &str = "qip_edge_policy_sequence";
    /// Gross intent over net order volume (blueprint §27) — the best single
    /// summary of whether the strategy set has genuine diversity. A histogram
    /// rather than a gauge because it is a per-pass quantity and a gauge would
    /// report whichever pass happened to be last before the scrape.
    pub const EDGE_NETTING_RATIO: &str = "qip_edge_netting_ratio";
    pub const EDGE_ORDERS_PLACED: &str = "qip_edge_orders_placed_total";
    pub const EDGE_INTENTS_CANCELLED: &str = "qip_edge_intents_cancelled_total";
    pub const EDGE_INTERNAL_CROSSES: &str = "qip_edge_internal_crosses_total";
    pub const EDGE_RECONCILIATION_BREAKS: &str = "qip_edge_reconciliation_breaks_total";
    /// The cell's link to the central plane, recorded by the node from the
    /// same counters its health body publishes. Charting them is what turns
    /// "this cell stopped talking to the centre" from a number that stopped
    /// increasing in a JSON blob nothing collects into a series.
    pub const EDGE_MESH_DELTAS: &str = "qip_edge_mesh_deltas_total";
    pub const EDGE_MESH_GRANTS: &str = "qip_edge_mesh_grants_total";
    pub const EDGE_MESH_POLICY_FRAMES: &str = "qip_edge_mesh_policy_frames_total";
    /// The uplink circuit to the centre, by `state`: `1` on the state it is
    /// in and `0` on the others.
    pub const EDGE_MESH_CIRCUIT: &str = "qip_edge_mesh_circuit";
    /// Uplink circuit readings, by `outcome`: `closed` when the circuit to the
    /// central plane could carry a delta and `open` when it was open or only
    /// probing. Counted beside [`EDGE_MESH_CIRCUIT`], whose one-hot gauge
    /// carries no good/total split; the `mesh-circuit-closed` objective is
    /// read from it.
    pub const EDGE_MESH_CIRCUIT_CHECKS: &str = "qip_edge_mesh_circuit_checks_total";
    /// The shortest fresh peer clock round trip, in milliseconds, across
    /// the cell's peer links (MESH-007): the measured latency to the nearest
    /// peer. Absent, not zero, while no peer has a fresh sample.
    pub const EDGE_PEER_ROUND_TRIP_MS: &str = "qip_edge_peer_round_trip_ms";
    /// Cycles this cell originated that reached their TTL without FIRE, so
    /// the cycle was refused and no leg was sent (R12-RES-7095): the peer
    /// mesh degrading, as a series an alert can read.
    pub const EDGE_PEER_CYCLES_EXPIRED: &str = "qip_edge_peer_cycles_expired_total";

    pub const KILL_SWITCH_TRIPPED: &str = "qip_kill_switch_tripped";
    pub const LIVE_FILLS: &str = "qip_live_fills_total";
    pub const LIMIT_BREACHES: &str = "qip_limit_breaches";
    pub const PERMISSION_DENIALS: &str = "qip_permission_denials_total";

    /// Reconciliation breaks the central plane absorbed from a cell report,
    /// by `direction`: `cell_over_venue`, `venue_over_cell`, `detail_only`
    /// where the quantities agree and the break is in the detail, or
    /// `unsent_fill` where a cell reported a fill on an order the centre
    /// never saw sent, or beyond the quantity it saw sent. The
    /// instrument and the cell are deliberately not labels — one is free
    /// text and the other is a fleet an operator can grow — so the series
    /// stays bounded by construction. Distinct from
    /// [`EDGE_RECONCILIATION_BREAKS`], which is what the cell itself found;
    /// this is what the centre acted on, and the two differ whenever a report
    /// was lost in transit.
    pub const CENTRAL_RECONCILIATION_BREAKS: &str = "qip_central_reconciliation_breaks_total";
    /// Reconciliations the centre judged, by `outcome`: `clean` or `break`
    /// (R12-OBS-7127). One per cell report the centre read, a refused report
    /// counting as a break, and one per wallet the LEARN stage reconciled
    /// against a custodian statement. [`CENTRAL_RECONCILIATION_BREAKS`] counts
    /// only the breaks and so carries no denominator: a quiet centre and a
    /// clean one read the same on it, which is why the `reconciliation`
    /// critical path evaluated unmeasured until this series existed. A cycle
    /// that judged nothing records nothing here.
    pub const CENTRAL_RECONCILIATIONS: &str = "qip_central_reconciliations_total";
    /// Scoped halts the central plane placed on a cell, by `cause`. The
    /// highest-consequence thing the plane does: a cell that stops trading
    /// because its book was wrong used to trip the kill switch and raise an
    /// incident without writing a series, so the one event an operator most
    /// needed to see was the one no chart could show.
    pub const CENTRAL_CELL_HALTS: &str = "qip_central_cell_halts_total";

    /// Strategy moves recorded by the lifecycle ledger, by the rung left
    /// (`from`) and the rung entered (`to`). Promotions and demotions are two
    /// series rather than one with a direction label, because an alert on
    /// demotions is the one that matters and should not have to filter. The
    /// strategy is not a label: rungs are seven and closed, strategies are
    /// however many the foundry proposes. A strategy demoted for decayed
    /// performance used to reach the ledger and no series, which made a
    /// capital-affecting action invisible to every operator.
    pub const STRATEGY_PROMOTIONS: &str = "qip_strategy_promotions_total";
    pub const STRATEGY_DEMOTIONS: &str = "qip_strategy_demotions_total";

    // The learning, counterfactual, attribution, bridge and universe series the
    // kernel records. They were declared beside the kernel's call sites for one
    // change and have moved here so the acceptance test that binds every
    // alert-policy descriptor to a registered name can see them: a name only
    // the call site knows is a name a dashboard query and the registry can
    // each spell differently without anything noticing. Labels on every
    // series below are bounded by an enum or a source-file literal, never by
    // an instrument, a hypothesis id or an order id.
    /// The Brier score over the platform's window of resolved theses — when it
    /// said seventy percent, did it happen seventy percent. A gauge, because it
    /// is a property of the window as it stands rather than a rate of anything.
    pub const BELIEF_BRIER_SCORE: &str = "qip_belief_brier_score";
    /// The factor future confidences would be scaled by to match outcomes. One is
    /// calibrated; below one the platform is overconfident.
    pub const BELIEF_CONFIDENCE_ADJUSTMENT: &str = "qip_belief_confidence_adjustment";
    /// How many informative evaluations the two gauges above rest on. A Brier
    /// score from three theses is not a Brier score, and this is what says so.
    pub const BELIEF_EVALUATIONS: &str = "qip_belief_evaluations";
    /// Causal edges the world model's graph has refused for citing a quantum
    /// result, over the graph's life (R12-QUANT-4044). A gauge of a monotone
    /// count, not a counter, because the graph owns the count and the cycle
    /// only publishes it; kept apart from the precedence pass's malformed
    /// edges so a quantum result offered as proof is not hidden among them.
    pub const CAUSAL_QUANTUM_CITATIONS_REFUSED: &str = "qip_causal_quantum_citations_refused";
    /// Per-horizon Brier score for calibration tracking, by `horizon`. Enables
    /// separate calibration analysis for different time horizons.
    pub const BELIEF_BRIER_SCORE_BY_HORIZON: &str = "qip_belief_brier_score_by_horizon";
    /// Per-horizon evaluation count for Brier score calculation, by `horizon`.
    pub const BELIEF_EVALUATIONS_BY_HORIZON: &str = "qip_belief_evaluations_by_horizon";
    /// Theses scored against what was published, by `verdict` — the learning
    /// engine's six-arm enum, so the label set is closed.
    pub const THESES_EVALUATED: &str = "qip_theses_evaluated_total";

    /// Declined paths priced by the twin, by the `gate` that declined them — the
    /// same names `qip_orders_refused_total` carries, from the same function.
    pub const COUNTERFACTUALS_SCORED: &str = "qip_counterfactuals_scored_total";
    /// Declined paths that, priced, would have beaten standing aside, by `gate`.
    /// Blueprint §12.3: a rule that vetoes mostly profitable paths is too tight,
    /// and this is the numerator of that ratio.
    pub const COUNTERFACTUAL_REGRETS: &str = "qip_counterfactual_regrets_total";
    /// Declined paths that were due for pricing and left for a later cycle because
    /// the per-cycle cap was reached. Counted rather than silently truncated.
    pub const COUNTERFACTUALS_DEFERRED: &str = "qip_counterfactuals_deferred_total";
    /// Opportunities the platform saw and could not grade, by `reason`
    /// (ADR 0148 decision 2): `expired_unworked`, `no_mechanism`,
    /// `undirected_claim`. Counted, never zeroed: a figure nobody computed
    /// would read as a miss that cost nothing. The label set is closed.
    pub const OPPORTUNITIES_UNPRICED: &str = "qip_opportunities_unpriced_total";
    /// Declined paths that will never be priced, by `reason` — the working set was
    /// full, or the twin refused the evaluation. Since the LEARN stage also
    /// prices the orders a venue *filled*, `reason="fill_capacity"` counts a
    /// fill that arrived while that queue was full, beside `capacity` for a
    /// refusal that did.
    pub const COUNTERFACTUALS_UNSCORED: &str = "qip_counterfactuals_unscored_total";
    /// Desk fills the venue reported and the desk declined to book because no
    /// ledger record could be made for them, by `reason`: `refused` (the
    /// ledger's own posting rules said no), `capacity` (the feed to the ledger
    /// is full) or `mismatch` (the fill names another order or venue than the
    /// submission it arrived in). A fill counted here is in neither the book
    /// nor the ledger, so the two still agree; it is also a reconciliation
    /// break against the venue and wants a person.
    pub const DESK_FILLS_UNLEDGERED: &str = "qip_desk_fills_unledgered_total";
    /// Delivery attempts of the desk's ledger records to the event fabric, by
    /// `outcome`: `shipped`, `deferred` (the fabric did not take them; they
    /// stay pending and are resent), `refused` (a record the ledger would
    /// refuse, or a hole in the chain, held back so it cannot stall the
    /// ledger's partition), `unlogged` (the fabric took them but the platform
    /// could not record the acknowledgement, so they stay pending and are
    /// resent) and `fenced` (a newer desk owns the partition; shipping
    /// stopped).
    pub const DESK_SHIP: &str = "qip_desk_ship_total";
    /// Desk ledger records booked and not yet acknowledged as delivered. Grows
    /// without bound only until the feed's own cap, past which fills are
    /// counted on `qip_desk_fills_unledgered_total` instead.
    pub const DESK_OUTCOMES_PENDING: &str = "qip_desk_outcomes_pending";
    /// `1` when the process has a fabric to ship the desk's records to, `0`
    /// when it was started without one and the records only queue.
    pub const DESK_SHIP_CONFIGURED: &str = "qip_desk_ship_configured";
    /// Feasibility refusals by `venue` and `constraint`, from both seams: the
    /// desk's order manager, where the venue is the broker's name, and the
    /// cells' reports, where it is the venue the intent named and the centre
    /// admitted. Blueprint §12.3's fourth row — "feasibility rejections
    /// cluster on one venue" — is keyed on this; `qip_orders_refused_total
    /// {control}` and `qip_edge_refusals_total{gate}` carry no venue and
    /// cannot key it. Both labels are bounded by configuration: `venue` by
    /// the broker name, the configured and granted venue list and the
    /// literal `unknown`; `constraint` by the `feasibility_*` gate constants
    /// of the two feasibility modules and the literal `other`.
    pub const FEASIBILITY_REFUSALS: &str = "qip_feasibility_refusals_total";
    /// How far the twin's simulated entry price was from the price the venue
    /// actually filled at, in signed basis points, by `venue` — blueprint
    /// §12.4's "fill error", measured on every filled order the LEARN stage
    /// prices. `(simulated − actual) / actual × 10⁴`, so on a buy a negative
    /// value means the twin filled cheaper than reality: the direction that
    /// flatters every counterfactual it prices. A histogram on
    /// `Histogram::signed_basis_points`, because the sign is the finding.
    /// Diagnostic and nothing else: no seam reads this series to withdraw a
    /// venue, narrow a size or move a bound, and the kernel's tests hold a
    /// venue's withdrawal to feasibility evidence alone. `venue` is bounded to
    /// the desk's one broker name — only desk fills are captured for the twin.
    pub const VENUE_FILL_ERROR_BPS: &str = "qip_venue_fill_error_bps";

    /// Refusals charged to the rule that made them, by `rule` — the limit's
    /// configured *name* (`order-notional`, `expected-shortfall`), never its
    /// kind, because two limits share a kind and a tally that merged them
    /// would propose loosening a bound that refused nothing. A refusal by two
    /// rules counts once under each. The label is bounded by the names in
    /// the boot-frozen `LimitSet` plus the four `feasibility::GATE_*`
    /// constants; nothing an order carries can mint a value. Beside
    /// `qip_orders_refused_total{control}`, which says *that* pre-trade risk
    /// refused and could not say which rule.
    pub const RULE_FIRED: &str = "qip_rule_fired_total";
    /// Defence records the LEARN stage wrote, by `rule` — blueprint §12.3's
    /// second row, a rule whose declined paths were mostly correctly declined.
    /// Counted only when the log accepted the record, so a defence re-derived
    /// from the same evidence on the next cycle charts nothing.
    pub const RULE_DEFENDED: &str = "qip_rule_defended_total";
    /// One while a rule stands recorded dormant — no fire for
    /// `RULE_DORMANCY_CYCLES` cycles across `RULE_DORMANCY_MIN_ORDERS`
    /// submitted orders — and zero otherwise, by `rule`. Written to zero for
    /// every limit at assembly and on every fire, so a rule that has never
    /// fired reads as a zero and not as an absent series.
    pub const RULE_DORMANT: &str = "qip_rule_dormant";
    /// Recalibration proposals the LEARN stage wrote, by `rule` — blueprint
    /// §12.3's first row, a rule that vetoed mostly profitable paths. A
    /// proposal and never a change: the bound moves only through a file two
    /// people signed for and a deployment mounted (ADR 0061). Counted only
    /// when the log accepted the record.
    pub const RULE_RECALIBRATION_PROPOSED: &str = "qip_rule_recalibration_proposed_total";
    /// Counterfactual findings put through the §12.4 trial gate, by
    /// `outcome` — `admitted`, `refused` or `uncharged`. The count of looks
    /// is the number a fixed threshold could never show: a platform that
    /// tests the same bar on every rule every cycle will eventually see one
    /// clear it by chance, and only the ratio of refused to admitted says
    /// how hard it was looking when it did. `uncharged` is the family's
    /// quarterly trial budget being spent, which reads as a silence on the
    /// other two arms and is a different fact from a finding that was tested
    /// and failed. Bounded by the three literals in
    /// `qip_kernel::counterfactual_trial::outcome`; nothing a finding
    /// carries can mint a value, and the subject is deliberately not a label
    /// because a rule name or an instrument is exactly the unbounded
    /// cardinality this module refuses.
    pub const COUNTERFACTUAL_TRIALS: &str = "qip_counterfactual_trials_total";

    /// Strategy families the foundry has registered, by `standing`: `funded`
    /// where at least one member stands at a capital-holding rung,
    /// `unfunded` where none does. Two fixed label values and never a family
    /// name — the foundry mints however many families a sweep produces, and
    /// a series keyed on one would be unbounded.
    ///
    /// Written on every LEARN stage **including when both arms are zero**,
    /// the discipline [`RULE_DORMANT`] follows, and here it is the whole
    /// point of the series rather than a nicety. Blueprint §12.3's fifth row
    /// asks for a family whose weight should be revised; ADR 0064 records
    /// that no weight in this platform is reachable to revise, so the honest
    /// deliverable is the measurement. A `funded` arm that reads zero cycle
    /// after cycle is the fact "this row has never had a subject" stated in
    /// a series a person can chart, rather than an absence that reads
    /// identically to a review that never ran.
    pub const FAMILY_STANDINGS: &str = "qip_family_standings";
    /// Misallocation findings the LEARN stage wrote — an unfunded family
    /// whose deflated evidence stands clear of every funded family's by the
    /// review's margin, on both sides of enough members to be a pattern.
    /// Unlabelled: the pair of family names is in the journal record, which
    /// is access controlled, and not in a series whose cardinality the
    /// foundry would set.
    ///
    /// A record and never a weight. Nothing reads this series or the record
    /// behind it to move a grant, a budget or a bound (ADR 0064), so it is
    /// deliberately not in `SERIES_THAT_MUST_PAGE`: a finding nobody can act
    /// on should not wake anybody.
    pub const FAMILY_MISALLOCATIONS: &str = "qip_family_misallocations_total";

    /// Orders a cell reported *sent* — accepted by the venue, not filled —
    /// counted as the centre registers them against later fills. Kept beside
    /// [`CENTRAL_FILLS_ATTRIBUTED`] so the two can be read against each
    /// other: for one slice the centre billed every sent order as a fill,
    /// and there was no series in which the two claims could disagree.
    pub const CENTRAL_ORDERS_SENT: &str = "qip_central_orders_sent_total";
    /// Cell fill shares the central plane booked to strategies, by `basis`:
    /// `contributor_vector`, the cell's own split of a venue-confirmed fill.
    /// A fill is booked only from a delta's `fills`; a sent order books
    /// nothing, whatever contributors it names.
    pub const CENTRAL_FILLS_ATTRIBUTED: &str = "qip_central_fills_attributed_total";
    /// Orders the centre registered as sent whose fills it has not yet booked,
    /// summed over cells: the outcome-to-ledger backlog (LEDGER-044). A gauge
    /// rather than a counter because it must fall back to zero once fills
    /// arrive; a value that stays above zero while fills should be landing is
    /// a ledger falling behind what the cells did.
    pub const CENTRAL_OUTCOME_BACKLOG: &str = "qip_central_outcome_backlog_orders";
    /// What the platform decided about who may have capital put to work, by
    /// `decision`: `granted` and `revoked` are the two arms of the
    /// eligibility registry's own decision enum, recorded where the registry
    /// adopts one; `refused_funding` is a funding a gate turned away before
    /// any book moved, recorded where that refusal is journalled.
    ///
    /// The user is deliberately not a label. A compliance decision is about a
    /// person, and a series labelled by person is a person's identity in
    /// every scrape, every retention window and every dashboard — the audit
    /// trail for that is the hash-chained event log, which is access
    /// controlled, and not a metric anything may read. The three values are
    /// fixed here and at the call sites, so the series is bounded whatever
    /// the deployment enrols.
    pub const CENTRAL_ELIGIBILITY_DECISIONS: &str = "qip_central_eligibility_decisions_total";
    /// Investment requests the mandate decided, by `outcome`: `admitted`, or
    /// the token of the limit that refused it — `no_mandate`, `eligibility`,
    /// `entitlement`, `currency`, `amount`, `investable_capital`,
    /// `risk_tolerance`. Eight values, bounded by the ledger's own
    /// `RefusedLimit` enum through the kernel's exhaustive `limit_name`.
    ///
    /// The failure this makes visible: a request surface can refuse every
    /// caller and look exactly like a surface nobody used. Which limit is
    /// doing the refusing is the difference between a mandate working and a
    /// product nobody can be sold, and until this series existed the only
    /// record was the event log, which nothing charts.
    ///
    /// Neither the user nor the strategy is a label, for the reason
    /// [`CENTRAL_ELIGIBILITY_DECISIONS`] gives: an outcome per person is a
    /// person's financial standing in every scrape.
    pub const CENTRAL_INVESTMENT_REQUESTS: &str = "qip_central_investment_requests_total";
    /// Venue registrations the platform adopted, by `source`: `configuration`
    /// for one the deployment committed and `operator` for one an
    /// authenticated person approved at runtime — the two arms of the
    /// kernel's `RegistrationSource`, and there is no third.
    ///
    /// The failure this makes visible: the two paths differ in who is
    /// accountable, and both ended in the same registry with nothing to tell
    /// them apart afterwards. A registration that appeared at runtime under
    /// nobody's review is the one an operator needs to see; a series in which
    /// it is indistinguishable from the committed set cannot show it. Neither
    /// the source id nor the operator is a label, for the reason
    /// [`CENTRAL_ELIGIBILITY_DECISIONS`] gives about people, and because the
    /// source list is a fleet a deployment can grow.
    pub const CENTRAL_REGISTRATIONS: &str = "qip_central_registrations_total";
    /// Internal crosses settled to both contributors' books at the mid.
    pub const CENTRAL_CROSSES_SETTLED: &str = "qip_central_crosses_settled_total";
    /// Orders and crosses the centre refused to settle, by `kind`. A cross naming
    /// two buyers carries no per-strategy size, and splitting it evenly would be a
    /// guess wearing the ledger's clothes.
    pub const CENTRAL_SETTLEMENTS_REFUSED: &str = "qip_central_settlements_refused_total";
    /// Attributions whose decomposition did not close. Must stay at zero; a
    /// non-zero here is unexplained P&L on the strategy books.
    pub const CENTRAL_ATTRIBUTION_FAILURES: &str = "qip_central_attribution_failures_total";

    /// Bridge transfers the platform failed on its own evidence, by `failure` —
    /// the bridge ledger's five-arm enum. Today only `source_reorg` is recorded,
    /// at the instant a reorganisation withdraws the block a transfer's deposit
    /// sat in; a transfer that kept waiting for finality on a block that no
    /// longer exists is value the destination could still credit against nothing.
    pub const BRIDGE_TRANSFERS_FAILED: &str = "qip_bridge_transfers_failed_total";

    /// Instruments in the assembled universe that are unfit to drive a capital
    /// decision — a licensing class that permits no production decision, a
    /// non-positive price, incoherent risk characteristics, or data quality
    /// below the floor. A gauge written once at assembly: the universe does not
    /// change under a running platform, and a degraded one should be visible
    /// before it produces a bad trade rather than after.
    pub const UNIVERSE_NOT_DECISION_GRADE: &str = "qip_universe_not_decision_grade";

    /// The exploration budget (blueprint §13.2): capital set aside for
    /// information gain rather than expected return, and therefore withheld
    /// from return-seeking sizing. A gauge written on **every** DECIDE pass,
    /// including the pass that sets nothing aside, because zero is the state
    /// a deployment is normally in and a series that appeared only when the
    /// budget was positive would leave an operator unable to tell "no share
    /// is configured" from "nothing is recording".
    pub const EXPLORATION_BUDGET: &str = "qip_exploration_budget";

    /// Of that budget, what the live probes have between them put at risk.
    pub const EXPLORATION_COMMITTED: &str = "qip_exploration_committed";

    /// What exploration has actually *spent*, cumulatively — §13.2's
    /// "reported separately from return-seeking capital", as a series rather
    /// than as a line buried in performance. The cost of learning read as
    /// drag is the cost of learning about to be cut.
    pub const EXPLORATION_SPEND: &str = "qip_exploration_spend";

    /// Probes selected, by `kind` — one of the five
    /// `qip_capital::ProbeKind` values, so the label set is fixed in source.
    pub const EXPLORATION_PROBES_SELECTED: &str = "qip_exploration_probes_selected_total";

    /// Probes closed, by `evidence` — `probed` where the probe was taken up
    /// and the answer is the probe's, `observed` where it expired unexercised
    /// and the subject was re-measured anyway. Two labels rather than one
    /// because only the first is evidence about probing, and a platform with
    /// no exploration execution path records exclusively the second.
    pub const EXPLORATION_PROBES_SETTLED: &str = "qip_exploration_probes_settled_total";

    /// The OpenObserve drain thread's own account of itself (ADR 0028), by
    /// `signal` (`metrics` or `traces`). Principle 10, "degrade, do not
    /// fail": a collector that is unreachable must not crash the process that
    /// noticed, and it must not do so *silently* either — a POST that fails
    /// and leaves no series behind is indistinguishable from a POST that
    /// never happened, and an operator would only find out from the graph
    /// that never filled in.
    pub const TELEMETRY_EXPORT_ATTEMPTS: &str = "qip_observability_export_attempts_total";
    pub const TELEMETRY_EXPORT_FAILURES: &str = "qip_observability_export_failures_total";

    /// The Cloud Monitoring push exporter's own account of itself (ADR 0121,
    /// R12-OBS-9143). Requests it attempted; requests that failed, by
    /// `reason` (`token`, `timeout`, `transport`, `refused`, `encoding`); and
    /// series that did not reach the API, by `reason` (`unencodable`,
    /// `over_budget`, `request_failed`). Every reason is an enum in
    /// `qip-telemetry-drain`. Two failure counters rather than one because a
    /// request and a series are different units: one refused request can
    /// cost two hundred series, and a series the API would refuse costs no
    /// request at all.
    pub const METRICS_EXPORT_REQUESTS: &str = "qip_metrics_export_requests_total";
    pub const METRICS_EXPORT_FAILURES: &str = "qip_metrics_export_failures_total";
    pub const METRICS_EXPORT_SERIES_DROPPED: &str = "qip_metrics_export_series_dropped_total";

    // Event fabric and ledger metrics. The event fabric carries platform
    // events; ledgers record amendments to authoritative state. Both are bounded
    // by their configured stream catalogue or known enums, never by order id or
    // key. Labelled by the stream catalogue's names, operational outcomes, or
    // refusal reasons, all bounded at deployment or in source.

    // Event fabric metrics (fabricd)
    pub const EVENT_FABRIC_APPEND: &str = "qip_event_fabric_append_total";
    /// Produce requests by the authenticated `identity` that made them and their
    /// `outcome`. The label is a name the committed identity table holds, so its
    /// cardinality is that table's. The check that asks whether the desk's two
    /// shippers have shipped reads the `success` count for `reflex:desk` and
    /// `reflex:desk-deep` on the broker's own `/metrics` (R12-FABRIC-1027).
    pub const EVENT_FABRIC_PRODUCE: &str = "qip_event_fabric_produce_total";
    pub const EVENT_FABRIC_APPEND_LATENCY_MS: &str = "qip_event_fabric_append_latency_ms";
    pub const EVENT_FABRIC_HIGH_WATERMARK: &str = "qip_event_fabric_high_watermark";
    pub const EVENT_FABRIC_ARCHIVED_THROUGH: &str = "qip_event_fabric_archived_through";
    pub const EVENT_FABRIC_DUPLICATES: &str = "qip_event_fabric_duplicates_total";
    pub const EVENT_FABRIC_REFUSALS: &str = "qip_event_fabric_refusals_total";
    pub const EVENT_FABRIC_SHED: &str = "qip_event_fabric_shed_total";
    pub const EVENT_FABRIC_FENCED: &str = "qip_event_fabric_fenced_total";
    pub const EVENT_FABRIC_LEADER_EPOCH: &str = "qip_event_fabric_leader_epoch";
    pub const EVENT_FABRIC_SERVING: &str = "qip_event_fabric_serving";
    pub const EVENT_FABRIC_SEGMENTS_SEALED: &str = "qip_event_fabric_segments_sealed_total";
    pub const EVENT_FABRIC_ARCHIVE_LAG: &str = "qip_event_fabric_archive_lag_segments";
    /// Archive-lag readings judged against the `fabric-archive-backlog`
    /// ceiling, by `outcome` (`within`, `over`): the good and total counts
    /// the objective is evaluated from, since a gauge alone keeps only the
    /// last reading and no fraction can be read off it.
    pub const EVENT_FABRIC_ARCHIVE_BACKLOG_CHECKS: &str =
        "qip_event_fabric_archive_backlog_checks_total";
    pub const EVENT_FABRIC_GROUP_LAG: &str = "qip_event_fabric_group_lag";
    /// Each consumer-group lag reading judged against the
    /// `fabric-consumer-lag` ceiling, by `outcome` (`within`, `over`).
    pub const EVENT_FABRIC_GROUP_LAG_CHECKS: &str = "qip_event_fabric_group_lag_checks_total";
    /// Each reading of the listener's `serving` gauge taken when the
    /// fabric's objectives are evaluated, by `outcome` (`serving`,
    /// `not_serving`): the good and total counts of
    /// `fabric-broker-availability`.
    pub const EVENT_FABRIC_SERVING_CHECKS: &str = "qip_event_fabric_serving_checks_total";
    /// Milliseconds the managed log took to answer one P0/P1 commit - the
    /// quorum acknowledgement (ADR 0111 Amendment 1) - by `class` and
    /// `outcome` (`committed`, `fenced`, `conflict`, `error`). The series
    /// the `fabric-publish-quorum-p99` objective is read from.
    pub const EVENT_FABRIC_QUORUM_ACK_MS: &str = "qip_event_fabric_quorum_ack_ms";
    /// Committed source records the cross-region mirror has not yet had
    /// acknowledged by the target, by `source_region` and `stream` (ADR 0119
    /// §2, R12-OBS-9148). Both labels come from the mirror's configured
    /// region list and committed stream set, refused at construction
    /// otherwise, so the series cannot grow a label value at runtime.
    pub const FABRIC_MIRROR_LAG_RECORDS: &str = "qip_fabric_mirror_lag_records";
    /// Seconds by which the oldest committed source record the mirror has
    /// not yet copied is older than the mirror's clock, by the same labels
    /// as [`FABRIC_MIRROR_LAG_RECORDS`]; zero when nothing is uncopied.
    pub const FABRIC_MIRROR_LAG_SECONDS: &str = "qip_fabric_mirror_lag_seconds";
    /// Readings of [`FABRIC_MIRROR_LAG_RECORDS`] taken by a mirror pass, by
    /// `outcome` (`within` or `over` the ceiling `fabric_objectives` declares
    /// for `fabric-mirror-lag`). The series that objective is read from
    /// (R12-OBS-9160); one count per measured stream per pass.
    pub const FABRIC_MIRROR_LAG_CHECKS: &str = "qip_fabric_mirror_lag_checks_total";
    /// Readings, taken at the same moment as [`FABRIC_MIRROR_LAG_CHECKS`], of
    /// whether any committed record was still unacknowledged by the
    /// second-region mirror, by `outcome` (`within` when none was, `over`
    /// when some was). The series `fabric-partition-under-replication` is read
    /// from (R12-OBS-9160, decisions 33.174 and 33.208): a record the mirror
    /// has not acknowledged is held in one region only, which for the
    /// replication-factor-one broker is what under-replicated means.
    pub const FABRIC_UNDER_REPLICATION_CHECKS: &str = "qip_fabric_under_replication_checks_total";

    // Edge journal metrics (edge-node)
    pub const EDGE_JOURNAL_RING_DEPTH: &str = "qip_edge_journal_ring_depth";
    pub const EDGE_JOURNAL_SPOOL_BYTES: &str = "qip_edge_journal_spool_bytes";
    pub const EDGE_JOURNAL_SPOOL_UNARCHIVED_BYTES: &str = "qip_edge_journal_spool_unarchived_bytes";
    pub const EDGE_JOURNAL_PRESSURE: &str = "qip_edge_journal_pressure";
    /// Which rung of the fabric bootstrap ladder supplied the endpoint, by
    /// `source` (`srv`, `cached`, `configured`): `1` on the one in force.
    pub const FABRIC_ADDRESS_SOURCE: &str = "qip_fabric_address_source";

    // Edge event fabric metrics (edge-node)
    pub const EDGE_EVENT_FABRIC_DRAIN: &str = "qip_edge_event_fabric_drain_total";
    pub const EDGE_EVENT_FABRIC_CONNECTED: &str = "qip_edge_event_fabric_connected";
    pub const EDGE_EVENT_FABRIC_INPUT_GAPS: &str = "qip_edge_event_fabric_input_gaps_total";
    pub const EDGE_EVENT_FABRIC_CONTROL_APPLIED: &str =
        "qip_edge_event_fabric_control_applied_total";
    pub const EDGE_EVENT_FABRIC_CONTROL_REFUSED: &str =
        "qip_edge_event_fabric_control_refused_total";
    pub const EDGE_EVENT_FABRIC_PASS_DURATION_MS: &str = "qip_edge_event_fabric_pass_duration_ms";
    /// Feed to decision to action on one cell pass, in milliseconds, as the
    /// node's pass meter times it: the series the reflex
    /// `decision-latency-p99` and `-p99.9` objectives are read from.
    pub const EDGE_DECISION_LATENCY_MS: &str = "qip_edge_decision_latency_ms";
    /// Milliseconds since the cell last heard each venue's feed, per venue
    /// per pass, as `Cell::work` reads it before the halt check. The series
    /// the `market-data-freshness` critical path is read from: a book older
    /// than the objective's threshold is a pass that decided on stale prices.
    pub const EDGE_BOOK_AGE_MS: &str = "qip_edge_book_age_ms";
    /// Milliseconds from the latest observed tick's event instant to the fast
    /// brain's observe instant, recorded once per cycle after a tick has been
    /// observed (R12-OBS-7123, owner decision 12 of 2026-11-29). The series the
    /// fast brain's evaluation of the `market-data-freshness` objective reads:
    /// it counts the feed's publication delay and a stalled feed or slow cycle
    /// breaches the same 1000 ms ceiling the edge node evaluates.
    pub const FASTBRAIN_MARKET_DATA_AGE_MS: &str = "qip_fastbrain_market_data_age_ms";
    /// Milliseconds from the cell's release of an order to the venue's first
    /// report on it, by venue: the series the reflex `venue-round-trip-time-p99`
    /// objective is read from. `qip_edge::telemetry::EDGE_VENUE_ACK_LATENCY_MILLIS`
    /// is this constant, so the recorder and the reader cannot name two series.
    pub const EDGE_VENUE_ACK_LATENCY_MS: &str = "qip_edge_venue_ack_latency_ms";
    /// Milliseconds the cell's Risk Gate took to decide one order, recorded
    /// around the gate's check wherever the cell consults it: the series the
    /// reflex `risk-gate-latency-p99` objective is read from.
    pub const EDGE_RISK_GATE_LATENCY_MS: &str = "qip_edge_risk_gate_latency_ms";
    /// Feed messages the cell's sequencer accounted for, by `outcome`:
    /// `delivered` (released in order) or `dropped` (sequences an abandoned
    /// gap established were lost). The series the reflex
    /// `dropped-feed-messages-zero` objective is read from.
    pub const EDGE_FEED_MESSAGES: &str = "qip_edge_feed_messages_total";

    // Ledger metrics (ledgerd)
    pub const LEDGER_COMMITS: &str = "qip_ledger_commits_total";
    pub const LEDGER_COMMIT_LATENCY_MS: &str = "qip_ledger_commit_latency_ms";
    pub const LEDGER_DUPLICATES: &str = "qip_ledger_duplicates_total";
    pub const LEDGER_PARKED_KEYS: &str = "qip_ledger_parked_keys";
    pub const LEDGER_LIVE_FILL_REFUSED: &str = "qip_ledger_live_fill_refused_total";
    pub const LEDGER_UNBALANCED_REFUSED: &str = "qip_ledger_unbalanced_refused_total";
    /// Custody reconciliation breaks found by `qip-ledgerd`, by `direction`
    /// (`ledger_over_venue`, `venue_over_ledger`; ADR 0130 decision 4,
    /// ADR 0442). One per instrument per statement compared.
    pub const LEDGER_CUSTODY_BREAKS: &str = "qip_ledger_custody_breaks_total";
    pub const LEDGER_LAG: &str = "qip_ledger_lag_records";
    pub const LEDGER_STORE_RETRIES: &str = "qip_ledger_store_retries_total";
    /// How long the longest-parked cell has been parked, in seconds. A park
    /// is the ledger's reconciliation mismatch: a record it could not book
    /// honestly, held until a gap fills or an operator releases it.
    pub const LEDGER_MISMATCH_AGE_SECONDS: &str = "qip_ledger_mismatch_age_seconds";
    /// Each reading of the outcome-to-ledger lag, judged against the
    /// `ledger-lag` objective's ceiling: `outcome` is `within` or `over`.
    pub const LEDGER_LAG_CHECKS: &str = "qip_ledger_lag_checks_total";
    /// Each reading of the mismatch age, judged against the
    /// `ledger-mismatch-age` objective's ceiling: `outcome` is `within` or
    /// `over`.
    pub const LEDGER_MISMATCH_AGE_CHECKS: &str = "qip_ledger_mismatch_age_checks_total";

    // The deep brain's research, ambient and operations loops
    // (`qip-deepbrain/src/{research,operations}.rs`). Every label is an enum
    // rendered by a fixed `as_str` — gap class, admission outcome, close
    // reason, pathway, disposition, runbook action — or an objective name
    // from `critical_paths::critical_path_slos`, never a subject, question
    // or instrument.

    /// Gaps the research loop raised and offered to its desk, by gap class
    /// and admission outcome (`queued`, `blocked`, `duplicate`, `refused`).
    pub const RESEARCH_GAPS: &str = "qip_research_gaps_total";
    /// Observations a detector made that could not be classified, by
    /// trigger. Counted rather than dropped: a detector that cannot say what
    /// is missing is a finding about the detector.
    pub const RESEARCH_UNCLASSIFIED: &str = "qip_research_unclassified_total";
    /// Items in the research queue after a sweep, in any state.
    pub const RESEARCH_QUEUE_ITEMS: &str = "qip_research_queue_items";
    /// Research items started within a sweep's budget.
    pub const RESEARCH_ITEMS_STARTED: &str = "qip_research_items_started_total";
    /// Research items closed, by reason.
    pub const RESEARCH_ITEMS_CLOSED: &str = "qip_research_items_closed_total";
    /// Unstarted research items withdrawn because their gap went quiet.
    pub const RESEARCH_ITEMS_WITHDRAWN: &str = "qip_research_items_withdrawn_total";
    /// Tick-replay campaigns the research loop opened, by trigger.
    pub const TICK_CAMPAIGNS_OPENED: &str = "qip_tick_campaigns_opened_total";
    /// Ambient attention decisions, by pathway and disposition.
    pub const AMBIENT_ATTENTION: &str = "qip_ambient_attention_total";
    /// One series per `qip_investment_agents::coverage::AmbientScope`: 1 when
    /// the sweep composed an informative finding evidencing that scope, 0
    /// when it did not (R12-AMBIENT-3027, ADR 0725). Written every sweep, so
    /// a deep brain whose attention router returned nothing reads 0 rather
    /// than keeping the last sweep's 1.
    pub const AMBIENT_SCOPE_COVERED: &str = "qip_ambient_scope_covered";
    /// R12-OBS-7132: the action guard's verdict on one channel-health
    /// dimension, by `channel`, `dimension` and `outcome`. Recorded from the
    /// verdicts the guard decided on, never from a re-run of the checks, by
    /// two writers: the deep brain's agency door
    /// (`qip_deepbrain::ambient_agency`), where `channel` is one constant
    /// (`qip_agency::outbox::OUTBOX_CHANNEL`, the only channel a draft may
    /// use), and `qip agency shadow` (`qip_cli::agency`), where `channel` is
    /// a channel the policy's tool registrations declare or the literal
    /// `unconfigured`; `dimension` is
    /// `qip_agency::guard::HealthDimension` — `identity_integrity`, `reach`,
    /// `provenance`, `violations`, `coordination`; `outcome` is `pass` or
    /// `fail`. A dimension the guard never reached for a draft is not
    /// counted for it, so `pass` is never a check that did not run.
    pub const AGENCY_CHANNEL_HEALTH: &str = "qip_agency_channel_health_total";
    /// Drafts the agency door appended to its outbox, by `channel` (one
    /// constant, as above). A retried draft that lands is counted when it
    /// lands; one held or abandoned is not.
    pub const AGENCY_DRAFTS_APPENDED: &str = "qip_agency_drafts_appended_total";
    /// Value-of-information requests, by outcome (`launched`, `halted`).
    pub const INFO_REQUESTS: &str = "qip_info_requests_total";
    /// The NOW estimate per domain, and its standard deviation.
    pub const NOW_STATE: &str = "qip_now_state";
    pub const NOW_UNCERTAINTY: &str = "qip_now_uncertainty";
    /// Incidents the operations loop opened on a level shift.
    pub const AIOPS_INCIDENTS: &str = "qip_aiops_incidents_total";
    /// Remediations attempted, by action and outcome (`applied`, `refused`,
    /// `failed`).
    pub const AIOPS_REMEDIATIONS: &str = "qip_aiops_remediations_total";
    /// Incidents triaged, by `severity` (`critical`, `major`, `minor` — the
    /// `qip_observability::aiops::Severity` enum, so the label is bounded).
    pub const AIOPS_INCIDENTS_TRIAGED: &str = "qip_aiops_incidents_triaged_total";
    /// Checks the autonomous test loop ran against a drafted replay fixture,
    /// by `outcome` (`cleared`, `still_shifted`, `awaiting_samples`,
    /// `no_longer_reproduces`). A fixture that stops reproducing its own
    /// shift is a regression test that no longer tests anything.
    pub const AIOPS_FIXTURE_CHECKS: &str = "qip_aiops_fixture_checks_total";
    /// Entities the operations graph holds.
    pub const AIOPS_ENTITIES: &str = "qip_aiops_entities";
    /// A critical-path objective's error budget consumed, and the
    /// observations it was evaluated on, by objective. Zero observations is
    /// unmeasured, never met.
    pub const SLO_BUDGET_CONSUMED: &str = "qip_slo_budget_consumed";
    pub const SLO_OBSERVATIONS: &str = "qip_slo_observations";
    /// Quantum solver attempts, by outcome (`succeeded`, `failed`). Only an
    /// attempt is counted; a cycle the router kept classical is not a job.
    pub const QUANTUM_JOBS: &str = "qip_quantum_jobs_total";
    /// Promoted model packages, by whether the artifact the promotion names
    /// was written where serving reads it (`written`, `failed`).
    pub const MODEL_PACKAGES: &str = "qip_model_packages_total";
    /// Requests to serve a model artifact through the platform's provider, by
    /// whether the provider served it (`served`) or refused it (`refused`).
    /// Recorded in `Platform::serve_model`, the one seam every consumer of a
    /// served score goes through, so a provider that refuses every artifact
    /// reads as a model-serving objective failing rather than as silence.
    pub const MODEL_SERVES: &str = "qip_model_serves_total";
    /// Seconds since the deep brain last promoted a model package: the
    /// central plane's model freshness, beside the edge's capability
    /// freshness. Absent, not zero, until a first package is promoted —
    /// a zero would read as a model promoted this instant.
    pub const MODEL_PACKAGE_AGE: &str = "qip_model_package_age_seconds";
    /// Each iteration's reading of that age against the freshness objective's
    /// ceiling, by outcome (`fresh`, `stale`): the good/total split the
    /// age gauge cannot carry (R12-OBS-9164).
    pub const MODEL_PACKAGE_FRESHNESS_CHECKS: &str = "qip_model_package_freshness_checks_total";
    /// Each sweep's reading of the research queue's depth against the
    /// queue-depth objective's ceiling, by outcome (`within`, `over`).
    pub const RESEARCH_QUEUE_CHECKS: &str = "qip_research_queue_checks_total";
    /// Each cycle's reading of a horizon's calibration against the
    /// calibration objective's Brier bound, by outcome (`within`,
    /// `breached`). Counted only once the horizon has enough resolutions to
    /// be judged, so an unjudged horizon adds nothing (R12-OBS-9164).
    pub const CALIBRATION_CHECKS: &str = "qip_calibration_checks_total";
    /// Each harvested quantum result in the outside-production benchmark
    /// lane, by whether its classical baseline is present (`with_baseline`,
    /// `missing_baseline`) (R12-OBS-9164, owner decisions 33.209/33.210).
    /// The production routing path does not record this series.
    pub const QUANTUM_CLASSICAL_CHECKS: &str = "qip_quantum_classical_checks_total";
    /// Fractional improvement of each harvested quantum result over its
    /// classical baseline on one committed benchmark instance. Signed:
    /// negative means the quantum result was worse and is still reported as
    /// carrying its baseline (R12-OBS-9164, owner decisions 33.209/33.210).
    pub const QUANTUM_CLASSICAL_DELTA: &str = "qip_quantum_classical_delta";
    /// Each agent tool call, one capability invocation through
    /// `AgentContext::authorise`, counted from the `AccessRecord`s of every
    /// agent run REASON journals, by outcome (`granted`, `denied`,
    /// `budget_refused`) (owner decision 13 of 2026-11-29, R12-OBS-9164).
    pub const AGENT_TOOL_CALLS: &str = "qip_agent_tool_calls_total";
}
