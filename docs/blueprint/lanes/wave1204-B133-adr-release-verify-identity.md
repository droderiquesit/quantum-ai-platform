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

## What this lane built, and what still waits

Built and tested (round 3, decision 33.413):

- `infrastructure/terraform/release-verify.tf`: the Google service account
  `qip-<env>-release-verify`, created in every environment (a Cloud Run
  module's inputs may not depend on whether the control plane exists, and the
  catalogue names the account). Its one Workload Identity binding
  (`roles/iam.workloadIdentityUser`) to `qip/qip-release-verify` is made in
  `modules/gitops-control-plane`, the one module that names the cluster's
  identity pool, and exists only once the root hands it the account. Its single
  grant is `roles/run.invoker` on qip-api (the catalogue's
  `release_verify_invoker`, mirrored in `gitops/envs/dev/invokers.yaml`).
  `modules/gitops-control-plane/tests/release-verify.tftest.hcl` and the
  `release_verify_identity` suite hold it: exactly two invokers on qip-api (the
  console and this account), one role, no anonymous principal, no project role.
- `gitops/kargo/overlays/dev/release-verify.yaml`: the Kubernetes service
  account and the Argo Rollouts `AnalysisTemplate` Job, which sends the identity
  token as `X-Serverless-Authorization` beside the Monitor bearer, the Secret
  mounted as a file, the image the vendored cli at the digest the environment
  pins. `gitops.rs` admits exactly `ServiceAccount` and `AnalysisTemplate`, in
  namespace `qip`, and refuses a third kind or another namespace.
- `docs/ops/runbooks/release-standing-secret.md`: the written step that makes
  the Kargo Secret carry the Monitor credential.

Still waits, all release acts: the Argo Rollouts `AnalysisTemplate` CRD on the
control plane and the resume of that cluster (ADR 0093); the Stage's
`verification` naming the template and the removal of `paper`'s bare http
promotion step (`base/releasetask.yaml`, bearer-only, fails closed until then);
the Secret created by the runbook; qip-api deployed.

## Decisions proposed

1. `paper`'s http promotion step is replaced by the verification in the same
   change that installs the CRD; until then it refuses, which is the ruling.
2. The overlay's service account annotation and the Terraform Workload Identity
   member are held equal by test, because a mismatch fails at the first run as
   an authentication error that reads as a missing deployment.
