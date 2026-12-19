# Game day: loss of the GitOps management plane (R12-RES-9176)

Requirement: on GitOps management-plane loss, running workloads continue,
reconciliation pauses, and the plane is recreated from Git. Check: stopping
Argo leaves services serving.

**Status: specified, not run.** It needs a deployed environment with the
control plane up and the RunServices synced. No Cloud Run service exists in
dev today (ADR 0093), so nothing below has produced a result, and no record
is committed. What *is* proven without a deployment is the repository half:
`backend/crates/tests/qip-acceptance/tests/gitops_independence.rs` shows no
RunService manifest, no Cloud Run module and no input wired into one names
the plane, and that every RunService is `deletion-policy: abandon`. That is
why the drill should pass; it is not the drill.

## What is being claimed, split so each half has its own evidence

| Claim | Evidence | State |
|---|---|---|
| A service's configuration does not reach Argo, Kargo, Config Connector or the cluster | the acceptance suite above, and `gitops-plane-loss.mjs config` against the deployed service | repo half **ran**; deployed half **not run** |
| Losing the plane's objects does not delete the services | `deletion-policy: abandon` on every RunService (acceptance test) | repo half **ran**; behaviour **not run** |
| Services keep serving while Argo and Kargo are at zero | Scenario A below | **not run** |
| Reconciliation pauses, then catches up | Scenario A, steps 5 and 9 | **not run** |
| The plane is recreated from Git and re-adopts the services without moving them | Scenario B | **not run** |

## An open contradiction the drill must settle

`infra.yml`'s `suspend` step comment says: "the Cloud Run services are
manifests this cluster reconciles, so they do not exist while it cannot
start." Every RunService carries `cnrm.cloud.google.com/deletion-policy:
abandon`, which says the opposite: destroying the cluster stops the
reconciler and leaves the services in place. Both cannot be true. Scenario B
is what decides. The comment is in a protected path, so it is not edited
here: `docs/blueprint/lanes/wave1204-W01-R12-RES-9176-protected.patch`
(`git apply --check` clean) rewords it to say what the tree holds, a design
that is unproven until this drill runs, and a person applies it. The drill's
finding then replaces that wording. If the services are deleted by a
cluster destroy, **the requirement is not met** and the row is a defect, not
a paperwork gap.

## Preconditions

- An environment other than prod (`dev`, `test` or `stage`; prod is refused by
  `infra.yml` and is never drilled), `gitops_enabled = true`, the Application
  `Synced` and `Healthy`, every RunService Ready.
- `node scripts/game-day/gitops-plane-loss.mjs config --project <p> --env <e>`
  prints `ok: N deployed service(s) are Ready and name nothing of the GitOps
  plane` (the post-deploy check; it exits non-zero and prints one `FAIL:` line
  per service otherwise). Run it first and again after each scenario.
- A host inside the environment's VPC to probe from (the services take
  `INGRESS_TRAFFIC_INTERNAL_ONLY`) and an identity token in a file, read with
  `--token-file`, never from the environment. `probe` requests each service's
  own health path (the ingress container's `startupProbe` path in its
  manifest: `/api/v1`, `/health`, `/sign-in` or `/healthz`) in the region its
  manifest declares in `spec.location`.
- The operator holds the cluster through the fleet gateway
  (`infrastructure/gitops/README.md`).

## Scenario A: Argo CD and Kargo at zero

1. **Baseline.** `config` passes. `probe` (below) returns 200 for every
   service; keep that output as `probes.before`.
2. **Queue a change.** Commit one harmless, reviewed edit that Config
   Connector would write onto the Cloud Run service itself: a service-level
   label (`qip-drill: <date>-<n>`) on one RunService manifest under
   `infrastructure/gitops/envs/<e>/`, and push it. Record its sha as
   `reconciliation.pending_commit` and the label as
   `reconciliation.queued_change` (`kind: "label"`, `key`, `value`).
   **A re-stated image digest is refused as the queued change.** It sets the
   service to the value it already holds, so a reconciler that kept running
   would leave the service looking identical, and "not on the service" at
   step 5 would prove nothing. A label is absent from
   `gcloud run services describe` until the reconciler writes it, and it does
   not create a revision, so `revision_changed_during_hold` stays meaningful.
3. **Fault.** Scale every Argo CD and Kargo controller Deployment and
   StatefulSet to zero replicas (`kubectl -n argocd scale ... --replicas=0`,
   and `kargo`'s namespace likewise). Record the replica counts before and
   after. Do not touch Config Connector: it is the reconciler's executor and
   losing it is Scenario B's concern.
4. **Hold at least 600 seconds.** Probe every service every 60 seconds, at
   least five probes per service, from outside the cluster. Each must return
   200. Keep them as `probes.during`; their timestamps must span the hold.
5. **Prove the pause.** At the end of the hold the queued label is not on
   the Cloud Run service (`gcloud run services describe`; the label is the
   field Config Connector would write), and the
   routed revision name is the one recorded at step 1
   (`revision_changed_during_hold: false`).
6. **Recovery.** Scale the controllers back to their recorded replica counts.
7. Wait for the Application to read `Synced` and `Healthy`.
8. `probe` again: `probes.after`, all 200.
9. **Prove the catch-up.** The queued label is now on the service
   (`reconciliation.applied_after_restore: true`).
10. `config` again.

## Scenario B: the cluster recreated from Git

Only after Scenario A has produced a `met` record, and only in `dev`.

1. Baseline as in A.1. Start a background probe loop, every 10 seconds, of
   every service for the whole scenario.
2. Dispatch `infra.yml` with `action: suspend`, `environment: dev` (a
   targeted destroy of the control-plane cluster alone; the etcd key, the
   controller identities and the registry zones stay in state). This needs
   the owner's dispatch; a builder does not run it.
3. With the cluster gone, `config` and the probe loop must still pass. A
   service that disappears here is the contradiction above, and ends the
   drill.
4. Dispatch `action: up`, then `action: apps`. The cluster, Argo CD, Kargo
   and Config Connector come back from the committed
   `infrastructure/gitops/bootstrap/` manifests (digest-pinned) and the
   `argocd/` Application, with no manual state.
5. Wait for the Application to read `Synced` and `Healthy`.
6. Pass criteria: the probe loop saw no non-200 across the whole scenario;
   every service's routed revision name is unchanged (the services were
   re-adopted, not recreated); `services_restarted` is 0.

## The record

One JSON file per run, committed under
`docs/ops/game-days/gitops-plane-loss/<date>-<environment>.json`, schema
`qip.game-day.gitops-plane-loss/v1`:

```
{
  "schema": "qip.game-day.gitops-plane-loss/v1",
  "environment": "dev",
  "commit": "<sha of the checkout the manifests came from>",
  "services": ["qip-dev-api", "..."],
  "fault": {"controllers_scaled_to_zero": true, "hold_seconds": 600},
  "probes": {"before": [{"service": "...", "status": 200, "at": "<iso>"}], "during": [], "after": []},
  "reconciliation": {"pending_commit": "<sha>", "queued_change": {"kind": "label", "key": "qip-drill", "value": "<date>-<n>"},
                     "pending_commit_during_hold": true,
                     "applied_during_hold": false, "applied_after_restore": true},
  "revision_changed_during_hold": false,
  "recreate": {"cluster_destroyed": true, "cluster_recreated_from_git": true,
               "application_synced_healthy": true, "services_restarted": 0,
               "services_continuously_answering": true},
  "verdict": "met"
}
```

`recreate` is omitted for a run of Scenario A alone. Check a record with
`node scripts/game-day/gitops-plane-loss.mjs validate <file>`; it refuses a
`met` the record does not support: a non-200 probe, a hold under 600 seconds,
fewer than five probes per service, probes that do not span the hold, a
queued commit that was not shown waiting, a queued change that is not a
service label (a digest re-stated cannot show a pause), or a recreate that restarted a
service. A `missed` record is committed too, with what failed, and the row
stays open.

## Not covered

Kargo promotions queued during the hold are not drilled separately; the
queued kustomization commit stands for them. Loss of a single Cloud Run
revision, a bad digest, and Binary Authorization refusals are other rows'.
