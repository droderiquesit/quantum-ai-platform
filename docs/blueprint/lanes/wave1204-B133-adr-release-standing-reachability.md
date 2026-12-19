# Draft ADR (unnumbered): the release-standing Stage check waits on a reachable control plane and an identity it can present

Status: Proposed. The number is claimed in `docs/adr/README.md` at acceptance,
not here. Amends nothing; adds to ADR 0504 and rests on ADR 0093.
Row: R12-OBS-9156.

## Context

ADR 0504 makes the `paper` Stage ask qip-api `GET /api/v1/release/<plane>` for
each plane its freight carries and refuse on anything but 200. Three things
stand between that and a promotion that has actually been refused or passed
by it:

1. **The control plane is suspended** (ADR 0093). No Kargo controller exists to
   evaluate the `http` step, so the Stage check has never run. This is the
   wait the row names.
2. **Reachability.** `envs/dev/api.yaml` declares
   `ingress: INGRESS_TRAFFIC_INTERNAL_ONLY`. A Kargo controller on the
   gitops cluster reaches the service only through the VPC.
3. **An identity Cloud Run accepts.** The only invoker bound on the api is the
   console's service account (`envs/dev/invokers.yaml`), and no anonymous
   invoker may exist (`gitops.rs` refuses one). Cloud Run's front end needs a
   Google identity token in `X-Serverless-Authorization`. Kargo's `http` step
   sends static headers; it cannot mint an identity token, and a downloaded
   service-account key is forbidden. The step as committed sends only
   `Authorization: Bearer <qip-release-standing token>`, which qip-api checks
   (Monitor role) once a request has passed the front end, and which the front
   end alone would reject.

## Decision

- The Stage check is committed with the dev address
  (`https://qip-dev-api-101249892564.us-east4.run.app`, the address
  `envs/dev/portal.yaml` already commits) and stays fail-closed. Until 1 to 3
  are resolved every promotion out of `paper` is refused, which is ADR 0504's
  ruling (a standing that cannot be read refuses).
- The token is checked by qip-api's own bearer authentication of its Monitor
  credential, not by Cloud Run IAM alone. IAM decides whether the caller may
  reach the service; the bearer token decides what it may read. Both are
  needed and neither replaces the other.
- No claim is made that the Stage check works until a promotion has been read
  to completion on a live Kargo. `scripts/post-deploy/release-standing.sh`
  proves the route half from inside the VPC; the Stage half waits on the three
  items above.

## What the owner has to rule (proposed, most restrictive first)

1. Resume the dev control plane (ADR 0093) or accept that the Stage check is
   unproven until then.
2. Pick the identity path. Candidates: a promotion step that obtains an
   identity token through the controller's Workload Identity, if Kargo gains
   one; an authenticating in-VPC proxy that adds `X-Serverless-Authorization`;
   or a second, VPC-only route with its own invoker for the Kargo service
   account. Do not grant `allUsers` or widen the console's grant.
3. Name where the `qip-release-standing` Kubernetes Secret in namespace `qip`
   (key `token`) is written from: the Secret Manager secret
   `qip-token-monitor-dev` that the api already mounts as a file
   (`QIP_TOKEN_MONITOR_FILE`) is the same credential, so a separate secret
   would need a second Monitor token in qip-api's configuration. Kargo reads
   the Secret through the Kubernetes API; it is neither an environment variable
   nor a file there, and no value is committed.

## What would make this wrong

If Kargo's `http` step adds a way to present a workload identity token, item 2
disappears and the Stage needs only the address and the Secret.
