# v13: a failed model promotion rollback

Companion to [the operator runbook](../RUNBOOK.md) and
[the incident playbooks](incidents.md). This page covers a model version that
was promoted, then failed re-evaluation, drifted, expired or collected a
red-team finding, and must be rolled back.

## What it means

A model is admitted to the registry per role with a pinned version, an owner,
an expiry date and a rollback path. It has role-fit evaluation, calibration
and hallucination tests, red-team results, cost, latency, data-residency and
provider-term review. A model that fails re-evaluation or drifts is retired,
and a red-team finding blocks promotion until it is fixed. A distilled reflex
package must be signed, attested and independently evaluated; the reflex path
refuses an unsigned package and calls no frontier model.

## First actions

1. Identify the model, version and role. Stop routing calls to it; the gateway
   refuses a model whose admission expired, failed re-evaluation or was
   retired. Do **not** edit the registry row to keep it admitted.
2. Roll back along the recorded rollback path to the previous admitted version
   or the recorded fallback. Confirm the gateway now routes only to admitted
   versions and that callers see the same answer shape.
3. Record the finding: what failed (calibration, drift, out-of-distribution
   test, red-team finding, cost or leakage), the evidence and the owner.
   A red-team finding blocks promotion of that version until the finding is
   fixed and re-reviewed.
4. Check the usage ledger and the strategies that consumed the model. Confirm
   no decision number came from a model and that grounded proposals still cite
   their evidence ids. Mark outputs that depended on the retired version for
   review.
5. If the model came from a distilled reflex package, verify the signature,
   attestation and independent evaluation record. An unsigned or unattested
   package is refused from the reflex path.
6. Record the incident and run the v13 bad-model rollback drill. Read the
   committed record in [`../game-days/README.md`](../game-days/README.md).

## Escalation

- **Model governance / solution architecture owner:** immediately, for any
  failed promotion or rollback.
- **Security reviewer:** when the cause is a red-team finding, prompt-injection
  failure, data leakage or a supply-chain concern.
- **Frontier AI owner:** when the gateway, registry or evaluation records are
  incomplete or a provider fails over during rollback.
- **Owner:** before promoting any replacement version with a new cost ceiling
  or provider. The decision is recorded in the dated owner-decisions record.

## Paper boundary

Nothing on this page opens a live order, moves real money or calls an
external service by itself. No frontier model is called from the order path,
and the paper-trading boundary is unchanged.
