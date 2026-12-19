# ADR NNNN (unnumbered draft, lane B133): The release-standing check reaches qip-api as a Kargo verification Job under a Workload Identity service account

Status: Proposed. The orchestrator numbers this.

## Context

Decision 33.386 settles how the `paper` Stage's release-standing check reaches
qip-api: ingress stays internal, the invoker is a named principal, and a bare
Kargo `http` step cannot mint a Google identity token. The check therefore
runs as a Job under a Kubernetes service account bound by Workload Identity to
a Google service account holding `roles/run.invoker` on qip-api and nothing
else, sending the identity token as `X-Serverless-Authorization` beside the
Monitor bearer (33.379) that qip-api authenticates itself.

## What this lane built, and what it did not

Built: `wave1204-B133-R12-OBS-9156-release-verify-draft.yaml` (the Kargo
`AnalysisTemplate` Job with both headers and the Secret mounted as a file),
`docs/ops/runbooks/release-standing-secret.md` (the written step that makes the
Kargo Secret carry the value `QIP_TOKEN_MONITOR_FILE` accepts), and
`release_verify_draft.rs`, which holds all three to the headers, the Secret
name and key, and the absence of any anonymous principal.

Not built, and why it is not a patch yet:

1. The identity objects (Google service account, the Workload Identity
   binding, the invoker on qip-api). qip-acceptance's `gitops` suite refuses an
   IAM manifest under `envs/` that binds anything but a Cloud Run service
   ("Grant it in Terraform, in the module that owns the resource"), so they
   belong in Terraform: a service account beside the console's in
   `modules/secrets`, an entry in `catalogue.tf`'s `api.invokers`, and the
   mirrored line in `envs/dev/invokers.yaml` that `infrastructure.rs` holds
   equal. That is a Terraform change this container could not validate
   (no terraform binary), so none was written.
2. The Kargo-side objects. The same suite says `infrastructure/gitops/kargo`
   holds Kargo's own resources only. A ServiceAccount and an Argo Rollouts
   `AnalysisTemplate` need that allowance widened, in a reviewed change to the
   test, and the Rollouts CRD on the control plane, which the suspended
   cluster (ADR 0093) does not run.

## Decisions proposed

1. Identity objects in Terraform as above; the bearer's Secret by the runbook.
2. The kargo-side allowance names exactly `ServiceAccount` and
   `AnalysisTemplate`, in namespace `qip`, and the test that admits them also
   refuses an AnalysisTemplate whose Job lacks either header.
3. `paper`'s bare http promotion step is replaced by the verification in the
   same change; until then it fails closed, which is the ruling.
