# v13: model provider outage and failover

Companion to [the operator runbook](../RUNBOOK.md) and
[the incident playbooks](incidents.md). This page covers a frontier model
provider that is down, degraded, slow or returning errors, and the failover
that follows.

## What it means

The provider-neutral model gateway routes calls by role, budget, latency and
policy across admitted providers and self-hosted models. It enforces
per-agent and per-strategy spend caps, records every call in the usage ledger,
and fails over when a provider degrades without changing the caller.
Determinism-required work cannot reach the gateway at all. No frontier model
is called from the order path, and no model output supplies a number a
decision depends on.

## First actions

1. Read the gateway and usage-ledger records for the role: failures, latency,
   refused calls and the active provider. Confirm the caller received the same
   answer shape after failover, and that failover moved to an admitted
   provider or a self-hosted model.
2. Confirm no caller routed determinism-required work to the gateway. If one
   did, stop it and record a defect; the structural gate must refuse it.
3. Check that spend caps held: an over-cap call is refused before dispatch,
   not trimmed afterwards. Do **not** raise a cap, admit a new model or enable
   `v13_model_providers` to clear an outage.
4. If no admitted provider serves the role, stop that slow-lane task and
   record a no-result. Do not fall back to an unadmitted model or call a
   provider directly.
5. Confirm no red-team finding or failed re-evaluation is attached to the
   model being used. A model past expiry or below its measured cost is
   retired; route to the admitted fallback.
6. Record the incident with the role, providers tried, failover time, refused
   calls and cost. Run the v13 provider-outage drill and read the committed
   record in [`../game-days/README.md`](../game-days/README.md).

## Escalation

- **Model platform owner / on-call engineer:** immediately, for any provider
  outage or sustained failover.
- **Security reviewer:** when a provider reports a data-leakage or
  prompt-injection failure, or when a model without a valid admission record
  was called.
- **Money Engine owner:** when a provider outage delays a cost posting or the
  daily close.
- **Owner:** to change a provider, admit a new model version with a cost
  ceiling, or enable a capability switch. The decision is recorded in the
  dated owner-decisions record.

## Paper boundary

Nothing on this page opens a live order, moves real money or calls an
external service by itself. The gateway only calls a provider that an owner
decision has enabled, and the paper-trading boundary is unchanged.
