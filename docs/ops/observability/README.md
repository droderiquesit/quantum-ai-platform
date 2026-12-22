# Observability

## What is instrumented

`qip-observability` provides metrics, traces and structured logs, injected
through `Telemetry` so that a test and a deployment differ only in what they
pass.

Every event carries a correlation id shared by the whole cycle, so any decision
can be reconstructed from the event log by a single key:

```rust
event_log.by_correlation(&correlation_id)
```

The log is a hash chain. `EventLog::verify_chain` returns the first broken
sequence number, so tampering is detectable rather than merely discouraged.

## The nine alerts

Nine, because each one means somebody should look now. An alerting policy that
fires on something nobody acts on trains people to ignore the ones that matter.

| Alert | Threshold | Runbook |
|---|---|---|
| Kill switch tripped | any trip, no duration | [kill-switch](../../operations/kill-switch.md) |
| Live fill in a non-production environment | any fill | should be impossible; two controls have failed |
| Risk limit breached for 15 minutes | 900s | [limit-breach](../../operations/limit-breach.md) |
| Agent attempted an ungranted capability | any, over 5 minutes | [permission-violation](../../operations/permission-violation.md) |
| An execution node halted, by kill switch, by policy or by the polled flag | any, per cell and source | [kill-switch](../../operations/kill-switch.md) |
| A node's book and its venue's record disagree | any break, over 5 minutes | [reconciliation-break](../../operations/reconciliation-break.md) |
| The centre acted on a report whose exposure disagrees with its envelope | any break, over 5 minutes | [reconciliation-break](../../operations/reconciliation-break.md) |
| A risk figure has been uncomputable for 15 minutes | 900s, per `figure` | inline, `main.tf:352-385` |
| Sign-off withheld because the book cannot be read | a withholding in each of two consecutive 30-minute windows | inline, `main.tf:446-474` |

Recount before quoting the number:
`grep -c '^resource "google_monitoring_alert_policy"' infrastructure/terraform/modules/observability/main.tf`
answers `9`. This section said "seven" until 2026-09-06, after two were added,
and `NOT-SCRAPED.md` separately carried "three edge policies" for a while,
which made the two groups sum to eight. A number nobody recounted is the thing
to distrust in this file.

**The last two fire on a control working, not on a control failing.** An
unevaluated risk figure or a withheld sign-off means the platform has stopped
trading that book — not that it is trading badly. There is no bad fill to go
looking for, because there is no fill. Both policies say so in their own first
line, and this table must not be read as contradicting them. They are two
facts and not one: the gauge is the state the read is in, and the counter is
the attribution — sign-off withheld with the liquidity read as the sole reason,
which says the risk monitor permitted new risk and compliance was enforced. A
read that fails on a minority of cycles never holds the gauge high for fifteen
continuous minutes and the platform still declined to trade on every one of
those cycles, so the counter catches what the gauge structurally cannot.

The seventh watches `qip_central_reconciliation_breaks_total`, whose
`direction` label is one of `cell_over_venue`, `venue_over_cell`,
`detail_only` or `unsent_fill`. The first three are the cell's own finding,
carried up on its report; the fourth is the centre's, since `3c2b789`: a
cell reported a fill on an order the centre never saw sent, or beyond the
quantity it saw sent. Both kinds halt that cell through the same path
(`CentralPlane::record_halt`, `backend/crates/runtime/qip-kernel/src/central/plane.rs:1398`),
and the policy's query has no direction filter, so a fill the platform has
no order behind pages once the policy exists.

Two series exist so that the two claims about a cell's trading can be read
against each other rather than one standing in for both:
`qip_central_orders_sent_total` counts the orders a cell reported sent —
accepted by the venue, not filled — and `qip_central_fills_attributed_total`
counts the fill shares the centre booked. For one slice the centre billed
every sent order as a fill, and there was no series in which the two could
disagree.

The fifth row's `source` label has three values, not two: `kill_switch` is an
operator or the platform tripping the switch, `policy` is the cell refusing on
its own envelope, and `polled` is the halt flag the node reads on its own
filesystem — the second wire of §46.2, so a node cut off from the centre can
still be stopped by hand on the machine. This table named only the first two
until 2026-09-05, while the policy's own inline documentation
(`modules/observability/main.tf:196-202`) named all three; an operator paged
on `source=polled` would have been reading a table saying that source does not
exist.

Defined in `infrastructure/terraform/modules/observability/main.tf`, each with
its runbook text inline, so the alert that fires carries its own instructions.
Every descriptor named is one `qip-observability` registers, and
`every_metric_an_alert_policy_queries_is_one_the_platform_emits` refuses a
policy naming one it does not.

## Why none of the nine exists yet

All nine stay gated on `workload_metrics_exist`, which is `false` in every
environment — commented out at `environments/dev/terraform.tfvars:128` and
defaulting false in both `terraform/variables.tf` and the module — because
Cloud Monitoring refuses a policy naming a descriptor it has never ingested.
Both planes emit and both are scrapable. **What is missing is proof of
ingestion**, and on today's evidence nothing has been shown to scrape any
process. A reconciliation break on either plane is recorded, and pages
nobody. Do not read this platform as observable.

The two halves of that gap are in different states, and the difference
matters to whoever picks this up:

* **The execution node** — the Ops Agent Prometheus receiver is declared in
  `modules/execution-node/templates/startup.sh.tftpl:209-231`, on the health
  port, every 30s. It is blocked only on a node existing: `execution_nodes`
  is `{}` in all four environments. Nothing is refused here.
* **The Cloud Run services** — the managed-Prometheus sidecar is declared in
  `modules/cloudrun`, rendered only once `metrics_collector_image_digest`
  names a mirrored, attested image. No environment does, and this half is
  **refused rather than pending**: the version mirrored at `vendor.yml` run
  11 (`cloud-run-gmp-sidecar` 1.9.2) fails the platform's own Trivy gate on
  CVE-2026-56854, an unfixed CRITICAL in `golang.org/x/crypto`, and carries
  two later advisories in `golang.org/x/crypto/ssh` fixed in 0.56.0. Newer
  tags exist (1.9.3 through 1.9.6, read 2026-10-24); by build stamp 1.9.6
  clears CVE-2026-56854 but not those two advisories, and no Trivy run has
  scanned it. No version is adopted; the blocker is upstream.

`infrastructure/terraform/modules/observability/NOT-SCRAPED.md` is the record,
with the commands that establish each of those claims, and it must be read
before `workload_metrics_exist` is flipped anywhere.

## What to watch that is not an alert

* **Budget utilisation per agent.** `AuditTrail::utilisation_by_agent`. An
  agent habitually running at 98% of its allowance is about to start failing.
* **Red team rejection rate.** `RedTeam::rejection_rate`. Near zero means the
  review is not doing anything; near one means the hypothesis generator is not.
* **Calibration.** `FeedbackEngine::calibrate`. A platform that is
  systematically overconfident will size positions on confidences it has not
  earned.
* **Suppressed opportunities.** The opportunity engine caps emissions per cycle
  and reports `suppressed_count` rather than silently truncating. A rising
  count means the queue is not being worked.
* **Feasibility refusals by venue.** `qip_feasibility_refusals_total{venue,constraint}`,
  from both seams — the desk's order manager and the cells' reports — and the
  window a venue is withdrawn on (ADR 0062). A `venue="unknown"` or
  `constraint="other"` bar is a cell shipping a venue no policy or grant names,
  or a gate outside the shared vocabulary; neither reaches the window. Locate
  the two recording sites with
  `grep -n 'names::FEASIBILITY_REFUSALS' backend/crates/runtime/qip-kernel/src/platform.rs`,
  and the withdrawals themselves on the event log under `venue.withdrawn`.
* **The twin's fill error.** `qip_venue_fill_error_bps{venue}`, a signed
  histogram: negative means the twin filled better than the venue did on the
  side taken, the direction that flatters every counterfactual. Diagnostic
  only — read by nothing that withdraws a venue or narrows a size — so a
  drift here is a fill model to recalibrate, not a control that fired.
  `grep -n 'names::VENUE_FILL_ERROR_BPS' backend/crates/runtime/qip-kernel/src/platform.rs`.

## Health

`GET /api/v1/health` answers the two questions a monitor needs:

```json
{"status":"ok","halted":false,"autonomy":"paper_trading","live_capable":false}
```

`live_capable` is read from the assembled platform, not from configuration, so
it answers "could this process reach a venue" rather than "what does the config
say".
