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
   - a bounded buffer: the drain keeps no queue. Each pass reads the registry
     afresh, so nothing can grow, and a failed pass is counted and backed off,
     bounded by `BACKOFF_CEILING`. A queue spanning a collector outage is not
     wanted (decision 33.462);
   - a failed push is counted, never retried inline;
   - off while the endpoint is unset: `QIP_OPENOBSERVE_URL` is unset in every
     deployment, and a URL with no organisation stops the process rather than
     draining nowhere;
   - a credential, when one exists, arrives as a Secret Manager file
     (`QIP_OPENOBSERVE_AUTHORIZATION_FILE`), never as a value in the
     environment.
3. **The OBS-025 guard is unchanged** (decision 33.462). The node calls a
   metrics-only entry point of `qip-telemetry-drain`, `spawn_metrics`, which takes
   the registry and no tracer, no logger and no `Telemetry`, so it cannot export a
   trace by construction. The node names neither the full drain nor any string
   OBS-025 bans, and a qip-acceptance test holds the node's reach into the drain
   to that one entry point. Narrowing a guard to admit a design was ruled the
   wrong direction: the design meets the guard.
4. **The collector's listener is in the egress bootstrap** (decision 33.468). The
   drain posts plaintext HTTP/1.1 by design, so it reaches the collector through
   the loopback `collector` listener, which routes only `POST` of the metrics path.
   The collector's host is a run.app name carrying the project number, which one
   static file cannot spell, so the file holds a token between marker comments and
   `modules/egress-proxy` substitutes it from the collector's own output, or strips
   the sections when there is none. Setting the endpoint on the node remains a
   release act; until the owner sets it, the node exports nothing to OpenObserve.

5. **The push authenticates twice, in two headers** (decision 33.481). The
   collector's Cloud Run ingress is internal and the node's account is its sole
   `roles/run.invoker`. The push carries the node's own Google identity token, minted
   by its metadata server for the collector's `https://<name>.run.app` origin
   (`QIP_OPENOBSERVE_AUDIENCE`), in `X-Serverless-Authorization`, which Cloud Run
   checks and does not pass on. `Authorization` stays OpenObserve's: a dedicated
   ingest-only user, created by a committed post-deploy script, stored in Secret
   Manager, fetched to tmpfs at boot and named to the push as a file
   (`QIP_OPENOBSERVE_AUTHORIZATION_FILE`). The root user is never used for ingest. The
   token is cached for ten minutes, a failed fetch counts as a failed push, and nothing
   retries inline. Whether a request from the node's Private Google Access subnet
   counts as internal ingress is **not stated** by Google's two pages read for this
   record (the ingress page says same-project VPC requests are internal; the private
   networking page says a Private Google Access subnet reaches the default run.app
   URL); the first push to the deployed collector is the observation.

## What it costs

- A thread on the execution node, off the pass path, taking a registry snapshot
  on an interval (15 seconds by default) and holding no lock while it talks to
  the collector.
- One more consumer of the node's egress path once the URL is set.
- Two exposition paths for the same registry (`/metrics` for the Ops Agent, the
  push for OpenObserve). They read one registry, so they cannot disagree about a
  value, but they can disagree about whether it was delivered.
- A shared bootstrap that is now rendered rather than read, so every rendering
  (sidecars, the node, the broker) runs the module's output.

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
