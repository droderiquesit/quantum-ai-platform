# ADR (draft): The model gateway is a service, and the only identity that may call a model

- **Status**: Proposed. Accepted under decision 33.270 (owner decisions of
  2026-12-10); numbered and indexed at the release step (33.287). Lane B83 does
  not claim a number.
- **Date**: 2026-12-18
- **Amends**: ADR 0102 (the fleet), its decision 5 (the harder stop), and the
  gateway paragraphs of R12-SEC-9078's earlier record.
- **Rows**: R12-SEC-9078.
- **Implemented in**: `scripts/model-gateway-service.mjs`,
  `scripts/model-gateway.mjs` (`gatewayCompletion`, `GATEWAY_URL`),
  `scripts/fleet/worker.mjs` (`FLEET_MODEL_GATEWAY_URL`),
  `infrastructure/fleet/` (`gateway_enabled`, `gateway_image`,
  `fleet-gateway`, `google_cloud_run_v2_service.gateway`,
  `infrastructure/fleet/gateway/Dockerfile`).

## Context

Until now the gateway was a library. `chatCompletion` refused a provider-model
pair that was not on `scripts/fleet/approved-models.json`, and refused a
custom base URL, but a caller that held `roles/aiplatform.user` could build the
Vertex request itself and the library never saw it. "Agents use approved models
only through one gateway" held for exactly as long as every caller chose to go
through it.

## Decision

1. **A separate identity holds the model-call right.** A Cloud Run service,
   `fleet-gateway`, runs as `fleet-gateway`, which holds `roles/aiplatform.user`
   at project level and nothing else. With `gateway_enabled = true` the worker
   `fleet-worker` no longer holds that role; it keeps read-only monitoring and
   its two prefix-conditioned bucket bindings.
2. **The service is the policy.** It accepts `model`, `messages` and
   `max_tokens` and nothing else. A base URL, a provider, an extra body or any
   other field is refused by name. The destination is fixed to Vertex AI in the
   service's own project, which comes from its environment and never from a
   request. A model that is not on the approved list for the vertex preset is
   refused (the list is empty today, so every pair is refused). `max_tokens`
   above the service's ceiling is refused, not clamped.
3. **Every request is audited.** One JSON line per request, answered or
   refused, on standard output, carrying an id, route, byte count, model,
   decision and upstream status, and no message content.
4. **The worker may invoke this service only.** `roles/run.invoker` on this one
   service, internal-only ingress, reached over the fleet VPC through Private
   Google Access (a private `run.app.` zone resolving to
   `private.googleapis.com`, created only with the gateway). The worker
   refuses a gateway address that is not an `https://<service>.run.app`
   address before it writes a ledger reservation.
   The service's own egress is `ALL_TRAFFIC` through the same VPC, so its
   only route is Google's APIs (the platform's `security_controls` suite
   refuses a workload that can reach the internet outside a NAT).
5. **Off by default, scale to zero.** `gateway_enabled` is false everywhere;
   the service has `min_instance_count = 0` and a `max_instance_count` equal to
   the fleet's parallelism. `worker_may_call_models = false` remains the harder
   stop and now removes the gateway's binding as it removed the worker's.

Decision 33.270's three conditions are met in the tree as follows: a separate
gateway identity holds the right (1); the worker keeps none (1); the gateway
refuses unlisted pairs and custom base URLs (2).

## Cost

The service's spend counts inside ADR 0102's USD 5/day non-model reserve
(USD 150/month), so the stated ceiling is that reserve and nothing extra.
Cloud Run with no minimum instances bills request time only; the ceiling in
dollars is to be priced in the deploy brief, as decision 33.270 states. The
model calls themselves stay under ADR 0102's USD 25/day ceiling, which the
dispatcher and the worker's ledger enforce unchanged.

## What would make this wrong

- **Internal ingress and the run.app zone are asserted by configuration, not
  by a connectivity test.** The plan proves what is asked for; whether a worker
  Job in the fleet VPC resolves and reaches the service is a post-deploy check
  (read the Job's first call against the service, and a Network Intelligence
  Center test to the service's private address).
- **Cloud Run authenticates the caller; the service does not.** The service
  trusts the platform's invoker check and does not itself inspect the identity
  token, so the audit line names the request and not the caller. If the
  invoker list ever grows past the worker, the record cannot say which caller
  sent what; a caller claim would have to be read from the token.
- **The service lets the approved list decide.** With the list empty nothing is
  admitted and the fleet does not run, as today. Admitting a model is still a
  reviewed commit after ADR 0102 gate 4.

## The paper-trading boundary

Untouched. No order path, autonomy ceiling or venue credential is involved.
The Terraform layer (`infrastructure/terraform/variables.tf` refusing
`supervised_live`, `limited_autonomous_live` and `autonomous_live`), the
composition roots' `AutonomyLevel::deployable` in `qip-api`, `qip-fastbrain`
and `qip-deepbrain`, and `qip-edge`'s `Cell` constructors are all unchanged.
