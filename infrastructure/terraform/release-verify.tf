# The identity the paper Stage's release-standing check runs as (decision
# 33.413, R12-OBS-9156; draft ADR wave1204-B133-adr-release-verify-identity.md).
#
# qip-api's ingress is internal and its invoker set is named principals
# (catalogue.tf `api.invokers`), so a check that wants `/api/v1/release/:plane`
# arrives as one of them. It runs as a Kubernetes Job under the Kubernetes
# service account `qip/qip-release-verify`; Workload Identity binds that account
# to the Google service account below, so the Job holds no key, and the Job sends
# that account's identity token as `X-Serverless-Authorization` beside the
# Monitor bearer qip-api authenticates itself.
#
# The Google account holds `roles/run.invoker` on qip-api (the catalogue's
# `invokers`, mirrored in gitops/envs/<env>/invokers.yaml) and nothing else: no
# project role, no other service, no secret, never an anonymous principal.
# `qip-acceptance`'s `release_verify_identity` suite holds each of those. It
# exists only where the control plane that runs Kargo does (`gitops_enabled`).
resource "google_service_account" "release_verify" {
  count = var.gitops_enabled ? 1 : 0

  project      = var.project_id
  account_id   = "qip-${var.environment}-release-verify"
  display_name = "qip ${var.environment} release-standing verification"
  description  = "The Kargo release-standing Job's identity: may invoke qip-api and nothing else (decision 33.413)."

  depends_on = [module.services]
}

# Workload Identity: the Kubernetes service account `qip-release-verify` in the
# Kargo namespace `qip` may act as the account above. One member, one role.
resource "google_service_account_iam_member" "release_verify_workload_identity" {
  count = var.gitops_enabled ? 1 : 0

  service_account_id = google_service_account.release_verify[0].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "serviceAccount:${var.project_id}.svc.id.goog[qip/qip-release-verify]"
}
