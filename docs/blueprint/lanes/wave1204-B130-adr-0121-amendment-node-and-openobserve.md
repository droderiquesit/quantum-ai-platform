# ADR (number to be assigned): Amends ADR 0121 — the execution node pushes its metrics to the one OpenObserve, in-process, beside the Ops Agent's push to Cloud Monitoring

- **Status**: Proposed. Drafted by wave 1204 lane B130 on 2026-12-19. The
  orchestrator numbers it at the release step (decision 33.287); a lane does
  not claim an ADR number. Accepted under owner decision 33.456 once numbered;
  its status line, its index row and the amendment line on ADR 0121 go in the
  release patch.
- **Amends**: ADR 0121 (Cloud Run metrics are pushed to Cloud Monitoring from
  the process). ADR 0121 covers the three central Cloud Run binaries and the
  Cloud Monitoring target; this adds the execution node and the OpenObserve
  target.
- **Keeps**: ADR 0026 option (a) for the node (the Ops Agent's Prometheus
  receiver carries `qip_edge_*` to Cloud Monitoring, unchanged), ADR 0028 and
  0156 section 5 (OpenObserve over OTLP/JSON; the exporter's one home is
  `qip-telemetry-drain`), ADR 0113 section 2, ADR 0112, ADR 0109 (no new
  package).
- **Rows**: R12-GCP-8036.

## Context

Decision 33.154 rules that the regional collector is "the Ops Agent Prometheus
receiver on each node, pushing through ADR 0121's push to the one OpenObserve".
The first half exists. The second cannot be configured: Google's Ops Agent
configuration page (read 2026-12-19, https://docs.cloud.google.com/stackdriver/
docs/solutions/agents/ops-agent/configuration; the page shows no last-updated
date) says, of metrics, "The Ops Agent sends metrics to Cloud Monitoring. You
can't configure it to export metrics to other services", and of both signals,
"You can't configure the Ops Agent to export logs or metrics to services other
than Cloud Logging and Cloud Monitoring". Its metrics pipelines take
`receivers` and `processors` and have no `exporters` key. The page's remark on
the Prometheus receiver is only a link; it was not followed, and `remote_write`
does not appear in the text read. So the Ops Agent cannot be the thing that
feeds OpenObserve.

The platform already has the thing that can: `qip-telemetry-drain`, one
exporter used by `qip-api`, `qip-fastbrain`, `qip-deepbrain`, `qip-fabricd` and
`qip-ledgerd`, reading a registry on its own thread and posting OTLP/JSON with
explicit timeouts. The node was the one binary on the metrics path that did not
run it, because the OBS-025 guard forbade the name `openobserve` anywhere under
`qip-edge-node`.

## Decision

1. **The node pushes its own registry**, in-process, with the shared drain
   (decision 33.456, option (a)). No second collector image is admitted
   (decision 33.456; it would be a new supply-chain admission under ADR 0109).
2. **ADR 0121's rules apply to it**, as decision 33.456 states them, and where
   the shared drain's shape already meets one, the record says so rather than
   claiming a new mechanism:
   - its own thread, never `Cell::work`: the drain starts in `main.rs` before the
     pass loop is built, and no file on the pass path names it (held by a test);
   - an explicit timeout on every call: the drain's HTTP client carries
     connect, read and write timeouts;
   - a bounded buffer that drops the oldest snapshot and counts each drop: the
     drain keeps **no queue**. Each pass reads the registry afresh, so there is
     no buffer that can grow and no snapshot to drop; a failed pass is counted
     (`qip_telemetry_drain::record`) and the next attempt backs off, bounded by
     `BACKOFF_CEILING` and never shorter than the interval. This meets the
     decision's bound by having nothing to bound; if the owner wants a queue
     that spans a collector outage, that is a new mechanism and a new record;
   - a failed push is counted, never retried inline;
   - off while the endpoint is unset: `QIP_OPENOBSERVE_URL` is unset in every
     deployment, and a URL with no organisation stops the process rather than
     draining nowhere;
   - a credential, when one exists, arrives as a Secret Manager file
     (`QIP_OPENOBSERVE_AUTHORIZATION_FILE`), never as a value in the
     environment.
3. **The OBS-025 guard is narrowed, not removed.** The name `openobserve` may
   appear in exactly three node files: the thin module, `main.rs` and `lib.rs`'s
   `pub mod`. Every trace spelling (`tracer.start(`, `tracer.export(`,
   `Tracer::new(`, `traces_url`) stays banned there and everywhere in the node and
   the edge crates, and the name stays banned in every edge crate and every other
   node file, the pass path included. The node records metrics only, and the
   tracer and logger it hands the drain are fresh ones that export no span or log
   the node never produced. This is the one part of the change that loosens a
   guard, so it is called out in the patch header for a person to read.
4. **Setting the endpoint is a release act**, and has a prerequisite this record
   does not build: the egress bootstrap (`infrastructure/egress/envoy.yaml`, the
   one file every node's proxy renders) has no listener for the collector, and the
   drain posts plaintext HTTP/1.1 by design, so it needs the proxy in front. Until
   that listener exists and the owner sets the URL, the node exports nothing to
   OpenObserve.

## What it costs

- A thread on the execution node, off the pass path, taking a registry snapshot
  on an interval (15 seconds by default) and holding no lock while it talks to
  the collector.
- One more consumer of the node's egress path once the URL is set.
- Two exposition paths for the same registry (`/metrics` for the Ops Agent, the
  push for OpenObserve). They read one registry, so they cannot disagree about a
  value, but they can disagree about whether it was delivered.
- A guard narrowed in three files of one crate.

## Alternatives rejected

- **Configure the Ops Agent to export to OpenObserve.** Its own documentation
  says it cannot be.
- **A second collector (an OpenTelemetry collector or vmagent) on the node.** A
  new vendored image and a new admission; refused by decision 33.456.
- **Leave OpenObserve fed by the central binaries only.** Then a region's node
  is the one place with no series in the one backend, which is what decision
  33.154's "per region" is meant to close.

## What would make this wrong

A measured cost on the node's pass from the drain thread (it should be none; the
pass path never touches it), or a collector outage long enough that a missing
span of series matters more than the simplicity of having no queue.
Ingestion is unproven: nothing has been shown to scrape or receive a node's
series, and the platform is still not described as observable (ADR 0156 section
5.4).
