#!/usr/bin/env bash
# Post-deploy reader for the node's metrics push (R12-GCP-8036, decisions 33.456,
# 33.462, 33.468, 33.481, 33.467): after the node-collector patch, the node's pushes
# must have reached the collector. A push nobody reads back is a push nobody knows
# works.
#
# It runs ON THE NODE, over IAP SSH, because the collector's ingress is internal and
# its one invoker is the node's own account. Read-only: a read of the node's own
# /metrics and one search request, nothing written. The two proofs are not the same
# and are not confused:
#
#   1. THE DECISIVE ONE, from the node's own registry: the push counts every pass on
#      `qip_observability_export_attempts_total{signal="metrics"}` and every pass the
#      collector did not accept on `qip_observability_export_failures_total{signal="metrics"}`.
#      Attempts minus failures is the number of pushes the collector accepted (a 2xx
#      through Cloud Run's check AND OpenObserve's). It needs no permission to search,
#      which matters because the ingest user is ingest-only (openobserve-ingest-user.sh
#      proves it) and so is refused a search.
#   2. INFORMATION, from the collector: the search the push's own two headers allow
#      (the node's identity token in X-Serverless-Authorization, minted by its metadata
#      server; the ingest credential's file in Authorization). Answered 200 it gives a
#      point count. Answered 401 or 403 it says which door refused: Cloud Run's (the
#      account is not the invoker, or the audience is wrong) or OpenObserve's (the
#      ingest-only user may not search, which is expected). It never decides the result.
#
#   PROJECT=<id> ZONE=<zone> INSTANCE=<node vm> OPENOBSERVE_URL=https://<collector>.run.app \
#     scripts/post-deploy/node-metrics-arrive.sh
#
# Exit status:
#   accepted pushes > 0          ok (and the search's answer is printed).
#   no push counted yet          UNMEASURED, exit 0: the node may not have run one.
#                                REQUIRE_METRIC=1 turns that into a failure; the release step
#                                sets it after the node has run longer than one push interval
#                                (decision 33.467).
#   pushes counted, none accepted  FAIL.
#   the node unreachable          FAIL.
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id}"
: "${ZONE:?set ZONE to the zone of the node}"
: "${INSTANCE:?set INSTANCE to the VM name of the node}"
: "${OPENOBSERVE_URL:?set OPENOBSERVE_URL to the https run.app address of the collector}"
ORG="${ORG:-default}"
STREAM="${STREAM:-qip_edge_work_passes_total}"
WINDOW_MINUTES="${WINDOW_MINUTES:-30}"
REQUIRE_METRIC="${REQUIRE_METRIC:-0}"
CREDENTIAL_FILE="${CREDENTIAL_FILE:-/run/qip/secrets/openobserve-authorization}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

[[ "$OPENOBSERVE_URL" =~ ^https://[a-z0-9][a-z0-9.-]*\.run\.app$ ]] || fail "OPENOBSERVE_URL is not an https run.app address"
[[ "$ORG" =~ ^[A-Za-z0-9_-]+$ ]] || fail "ORG is not a plain organisation name"
[[ "$STREAM" =~ ^[a-z0-9_]+$ ]] || fail "STREAM is not a plain metric name"
[[ "$WINDOW_MINUTES" =~ ^[0-9]+$ && "$WINDOW_MINUTES" -ge 1 ]] || fail "WINDOW_MINUTES must be a whole number of minutes"
[[ "$CREDENTIAL_FILE" =~ ^/[A-Za-z0-9._/-]+$ ]] || fail "CREDENTIAL_FILE is not a plain path"
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ && "$ZONE" =~ ^[a-z0-9-]+$ && "$INSTANCE" =~ ^[a-z0-9-]+$ ]] || fail "PROJECT, ZONE or INSTANCE is not a plain name"

HEALTH_PORT="${HEALTH_PORT:-8080}"
[[ "$HEALTH_PORT" =~ ^[0-9]{2,5}$ ]] || fail "HEALTH_PORT is not a port"

node_ssh() { gcloud compute ssh "$INSTANCE" --project "$PROJECT" --zone "$ZONE" --tunnel-through-iap --command "$1" --quiet; }

# 1. The node's own counters.
scrape="$(node_ssh "curl -sf --max-time 10 localhost:${HEALTH_PORT}/metrics")" \
  || fail "the node ${INSTANCE} could not be reached over IAP SSH, or its /metrics did not answer"
series() { # name -> value of qip_<name>{signal="metrics"...}, 0 when absent
  printf '%s\n' "$scrape" | awk -v n="$1" 'index($1, n "{") == 1 && $1 ~ /signal="metrics"/ { total += $NF } END { print total + 0 }'
}
attempts="$(series qip_observability_export_attempts_total)"
failures="$(series qip_observability_export_failures_total)"
accepted=$((attempts - failures))

# 2. The collector's own answer, reported and never decisive.
end_us="$(($(date -u +%s) * 1000000))"
start_us="$(($(date -u -d "-${WINDOW_MINUTES} minutes" +%s) * 1000000))"
body="$(printf '{"query":{"sql":"SELECT count(*) AS points FROM \\"%s\\"","start_time":%s,"end_time":%s,"from":0,"size":1}}' "$STREAM" "$start_us" "$end_us")"
remote="set -eu
tok=\$(curl -sf --max-time 5 -H 'Metadata-Flavor: Google' 'http://169.254.169.254/computeMetadata/v1/instance/service-accounts/default/identity?audience=${OPENOBSERVE_URL}&format=full')
auth=\$(sudo cat ${CREDENTIAL_FILE})
curl -s --max-time 30 -w '\\nHTTP_STATUS:%{http_code}\\n' -X POST -H \"X-Serverless-Authorization: Bearer \$tok\" -H \"Authorization: \$auth\" -H 'Content-Type: application/json' -d '${body}' '${OPENOBSERVE_URL}/api/${ORG}/_search'"
search="$(node_ssh "$remote" 2>/dev/null || true)"
status="$(printf '%s\n' "$search" | sed -n 's/^HTTP_STATUS:\([0-9]*\)$/\1/p' | tail -1)"
payload="$(printf '%s\n' "$search" | sed '/^HTTP_STATUS:/d')"
case "$status" in
  200) points="$(printf '%s' "$payload" | sed -n 's/.*"points":\([0-9]*\).*/\1/p' | head -1)"
       echo "note: the collector's search answered 200 with ${points:-?} point(s) of ${STREAM} in the last ${WINDOW_MINUTES} minutes" ;;
  403) echo "note: the collector's search was answered 403 by Cloud Run: if pushes are not being accepted, the node's identity token is the first suspect (the account must be the service's invoker and the audience ${OPENOBSERVE_URL})" ;;
  401) echo "note: the collector's search was answered 401 by OpenObserve: expected for an ingest-only user, which may not search; the counters above are the proof" ;;
  "") echo "note: the search could not be made from the node" ;;
  *) echo "note: the collector's search answered ${status}" ;;
esac

if [ "$attempts" -eq 0 ]; then
  if [ "$REQUIRE_METRIC" = "1" ]; then
    fail "the node has counted no metrics push and REQUIRE_METRIC=1 (decision 33.467)"
  fi
  echo "UNMEASURED: the node has counted no metrics push yet. It may not have the push configured or may not have run one. Rerun with REQUIRE_METRIC=1 once it has."
elif [ "$accepted" -gt 0 ]; then
  pass "${accepted} metrics push(es) accepted by the collector (${attempts} attempted, ${failures} not accepted)"
else
  fail "the node attempted ${attempts} metrics push(es) and the collector accepted none (${failures} failed)"
fi
