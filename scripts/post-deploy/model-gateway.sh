#!/usr/bin/env bash
# Post-deploy check for the model gateway (R12-SEC-9078, decision 33.270), run
# by a person after the release acts: the gateway image pushed by digest, the
# fleet root applied with gateway_enabled = true, and at least one packet run.
#
# Read-only, and it holds no credential of its own: it uses the operator's own
# gcloud login to list, describe and read, and it executes no Job, calls no
# model, writes no object and changes no binding. Three things are checked:
#
#   1. A real Job-to-gateway call succeeded. Not made here (a call is spend),
#      but read back: the gateway's own audit line, `model_gateway_request`
#      with decision `forwarded` and upstream status 200, in the last
#      FRESHNESS_HOURS hours (scripts/model-gateway-service.mjs writes it).
#   2. The fleet VPC's connectivity tests read as the plan says: Google APIs
#      reachable and the internet unreachable (infrastructure/fleet/main.tf
#      `egress_probes`, which the run.app zone and the gateway's own egress
#      rely on).
#   3. A direct Vertex call from the worker identity is refused. Not made here
#      (it would need that identity's credential); the cause of the refusal is
#      read instead: the worker holds no roles/aiplatform.user at project
#      level and only the gateway identity does.
#
# The qip-acceptance `post_deploy_scripts` suite reads this file and the files
# it names and fails when a name here is not one they carry.
#
# Usage:
#   PROJECT=algorik-platform-dev REGION=us-east4 scripts/post-deploy/model-gateway.sh
#
# Exit status: 0 when every check passed, 1 on the first failure (named).
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the fleet}"
: "${REGION:?set REGION, e.g. us-east4}"
FRESHNESS_HOURS="${FRESHNESS_HOURS:-24}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

# 1. The call that went through the gateway, from its own audit record.
since="$(date -u -d "-${FRESHNESS_HOURS} hours" +%Y-%m-%dT%H:%M:%SZ)"
forwarded="$(gcloud logging read \
  "resource.type=cloud_run_revision AND resource.labels.service_name=fleet-gateway AND jsonPayload.event=model_gateway_request AND jsonPayload.decision=forwarded AND jsonPayload.upstream_status=200 AND timestamp>=\"${since}\"" \
  --project "$PROJECT" --limit 1 --format 'value(jsonPayload.id)')"
[ -n "$forwarded" ] || fail "no forwarded 200 request in fleet-gateway's audit log in the last ${FRESHNESS_HOURS}h; run one packet with the gateway enabled, then re-run"
pass "fleet-gateway forwarded a request that Vertex answered 200 (${forwarded})"

# 2. The fleet VPC's two connectivity tests read as expected.
for probe in "fleet-egress-to-google-apis:REACHABLE" "fleet-egress-to-internet:UNREACHABLE"; do
  name="${probe%%:*}"
  expected="${probe##*:}"
  got="$(gcloud network-management connectivity-tests describe "$name" \
    --project "$PROJECT" --format 'value(reachabilityDetails.result)')"
  [ "$got" = "$expected" ] || fail "${name} reads ${got:-nothing}, expected ${expected}"
  pass "${name} reads ${expected}"
done

# 3. Who holds the model-call right: the gateway, and not the worker.
holders="$(gcloud projects get-iam-policy "$PROJECT" \
  --flatten 'bindings[].members' \
  --filter 'bindings.role=roles/aiplatform.user' \
  --format 'value(bindings.members)')"
echo "$holders" | grep -q "^serviceAccount:fleet-gateway@" \
  || fail "fleet-gateway does not hold roles/aiplatform.user; the gateway cannot call a model"
echo "$holders" | grep -q "^serviceAccount:fleet-worker@" \
  && fail "fleet-worker still holds roles/aiplatform.user; a direct Vertex call from the worker would not be refused"
pass "roles/aiplatform.user is the gateway's and not the worker's"

echo "all model-gateway post-deploy checks passed"
