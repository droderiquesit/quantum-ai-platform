#!/usr/bin/env bash
# Post-deploy check for qip-api's custody-halt pull (R12-LEDGER-5022,
# decisions 33.341, 33.343 and 33.351), run by a person after the
# R12-CAPITAL-4086 ledger-link flip is deployed to dev. Read-only: one GET to
# /api/v1/metrics; it changes nothing.
#
# It must run from inside the VPC (the service's ingress is internal) by an
# identity holding roles/run.invoker on the service. The Cloud Run front end
# reads an identity token from X-Serverless-Authorization, which leaves
# Authorization for the app's own bearer token. Tokens are read from Secret
# Manager into variables and are never printed.
#
# What it proves on the committed configuration (dev's api.yaml sets no
# QIP_MESH_CELLS, decision 33.351):
#   1. no bearer token                          -> 401 on /api/v1/metrics
#   2. a monitor token reaches /api/v1/metrics  -> 200
#   3. qip_api_custody_halts_pulled_total and
#      qip_api_custody_halts_acknowledged_total are on the scrape: the
#      no-mesh carrier (halt_intake::carry_to_centre, patch
#      wave1204-B136-R12-LEDGER-5022-custody-halt-no-mesh-apps.patch) pulled
#      qip-ledgerd's outbox after the first cycle. If absent: UNMEASURED,
#      and exit 1 under REQUIRE=1.
#   4. acknowledged <= pulled: a halt is acknowledged only after its cell's
#      own delta confirms it (decision 33.343), so on dev with no cell a
#      halt stays in the ledger's outbox and the pulled counter outruns the
#      acknowledged one.
#   5. The ledger's own qip_ledger_custody_halt_oldest_unacknowledged_seconds
#      gauge is not read: nothing on the committed deployment scrapes it
#      (qip-ledgerd's /metrics sits behind mutual TLS admitting qip-api's
#      certificate alone, modules/ledgerd runs no Ops Agent receiver, and
#      workload_metrics_exist is false). The two qip-api series above are the
#      custody-halt check on the committed configuration.
#
# Usage:
#   API_URL=https://qip-dev-api-101249892564.us-east4.run.app \
#   PROJECT=algorik-qip-dev ENVIRONMENT=dev \
#   scripts/post-deploy/custody-halt.sh
#
# Exit status: 0 when every check passed, 1 on the first failure (named).
set -euo pipefail

: "${API_URL:?set API_URL to the qip-api address}"
: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ENVIRONMENT:?set ENVIRONMENT, e.g. dev}"
REQUIRE="${REQUIRE:-0}"
PULLED="qip_api_custody_halts_pulled_total"
ACKNOWLEDGED="qip_api_custody_halts_acknowledged_total"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

identity="$(gcloud auth print-identity-token --audiences="$API_URL")"
token="$(gcloud secrets versions access latest --project "$PROJECT" \
  --secret "qip-token-monitor-${ENVIRONMENT}")"

# get <token-or-empty> <outfile>: print the HTTP status, write the body.
get() {
  local args=(-sS -o "$2" -w '%{http_code}' --max-time 10
    -H "X-Serverless-Authorization: Bearer ${identity}")
  if [ -n "$1" ]; then args+=(-H "Authorization: Bearer $1"); fi
  curl "${args[@]}" "${API_URL}/api/v1/metrics"
}

status="$(get "" "$work/unauth")"
[ "$status" = "401" ] || fail "a request with no bearer token was answered ${status}, expected 401"
pass "no bearer token is refused (401)"

status="$(get "$token" "$work/scrape")"
[ "$status" = "200" ] || fail "the monitor token was answered ${status} on /api/v1/metrics, expected 200"
pass "a monitor token reaches /api/v1/metrics (200)"

metric() { # series
  awk -v name="$1" '$1 == name { print $2; found = 1; exit } END { if (!found) print "" }' "$work/scrape"
}

pulled="$(metric "$PULLED")"
acknowledged="$(metric "$ACKNOWLEDGED")"
if [ -z "$pulled" ] || [ -z "$acknowledged" ]; then
  for series in "$PULLED" "$ACKNOWLEDGED"; do
    if ! grep -q "^${series} " "$work/scrape"; then
      if [ "$REQUIRE" = "1" ]; then
        fail "${series} is absent from /api/v1/metrics: the custody-halt pull has not run since the ledger link was deployed (wave1204-B136-R12-LEDGER-5022-custody-halt-no-mesh-apps.patch must be in the qip-api image and one cycle must have run)"
      fi
      echo "UNMEASURED: ${series} is absent from /api/v1/metrics in this scrape; rerun with REQUIRE=1 after a cycle has pulled the ledger's custody-halt outbox"
    fi
  done
else
  [[ "$pulled" =~ ^[0-9]+$ && "$acknowledged" =~ ^[0-9]+$ ]] \
    || fail "the custody-halt counters are not whole numbers: pulled=${pulled} acknowledged=${acknowledged}"
  [ "$acknowledged" -le "$pulled" ] \
    || fail "acknowledged=${acknowledged} exceeds pulled=${pulled}: a halt was acknowledged without being pulled"
  pass "the custody-halt pull ran without a mesh: pulled=${pulled}, acknowledged=${acknowledged}; a halt stays unacknowledged until a cell confirms it (decision 33.343)"
fi

echo "UNMEASURED: qip_ledger_custody_halt_oldest_unacknowledged_seconds is not scraped on the committed deployment (the ledger's /metrics sits behind mutual TLS admitting qip-api's certificate alone, modules/ledgerd runs no Ops Agent receiver and workload_metrics_exist is false); the two qip-api series above are the custody-halt check."
