#!/usr/bin/env bash
# Post-deploy reader for the node's metrics push (R12-GCP-8036, decisions
# 33.456, 33.462, 33.468, 33.467): after the owner has applied the node's
# collector URL, the node's own series must have reached the collector. A push
# nobody reads back is a push nobody knows works.
#
# Read-only: one search request to the collector, with the operator's own
# identity token, and nothing written. Run by a person after the node-enable
# act, the collector's service and the node-collector patch:
#
#   OPENOBSERVE_URL=https://<collector run.app host> scripts/post-deploy/node-metrics-arrive.sh
#
# It asks the collector's search API how many points the node's pass counter
# (`qip_edge_work_passes_total`) has in the last WINDOW_MINUTES, in the
# organisation ORG (default `default`). Zero points is UNMEASURED and exits 0:
# a node that has not run a pass, or a collector that has received nothing,
# cannot be told apart from here, and the answer is not a pass. REQUIRE_METRIC=1
# turns that report into a failure; the release step sets it only after the
# node has run for longer than one push interval (decision 33.467).
#
# Exit status: 0 when points arrived (or UNMEASURED without the switch), 1 on
# any failure, named.
set -euo pipefail

: "${OPENOBSERVE_URL:?set OPENOBSERVE_URL to the https run.app address of the collector}"
ORG="${ORG:-default}"
STREAM="${STREAM:-qip_edge_work_passes_total}"
WINDOW_MINUTES="${WINDOW_MINUTES:-30}"
REQUIRE_METRIC="${REQUIRE_METRIC:-0}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

[[ "$OPENOBSERVE_URL" =~ ^https://[a-z0-9.-]+\.run\.app$ ]] || fail "OPENOBSERVE_URL is not an https run.app address"
[[ "$ORG" =~ ^[A-Za-z0-9_-]+$ ]] || fail "ORG is not a plain organisation name"
[[ "$STREAM" =~ ^[a-z0-9_]+$ ]] || fail "STREAM is not a plain metric name"
[[ "$WINDOW_MINUTES" =~ ^[0-9]+$ && "$WINDOW_MINUTES" -ge 1 ]] || fail "WINDOW_MINUTES must be a whole number of minutes"

token="$(gcloud auth print-identity-token --audiences="$OPENOBSERVE_URL")" || fail "no identity token from gcloud"
end_us="$(($(date -u +%s) * 1000000))"
start_us="$(($(date -u -d "-${WINDOW_MINUTES} minutes" +%s) * 1000000))"
body="$(printf '{"query":{"sql":"SELECT count(*) AS points FROM \\"%s\\"","start_time":%s,"end_time":%s,"from":0,"size":1}}' "$STREAM" "$start_us" "$end_us")"

reply="$(curl -sf --max-time 30 -H "Authorization: Bearer ${token}" -H 'Content-Type: application/json' \
  -d "$body" "${OPENOBSERVE_URL}/api/${ORG}/_search")" || fail "the collector's search did not answer (${OPENOBSERVE_URL}/api/${ORG}/_search)"

points="$(printf '%s' "$reply" | sed -n 's/.*"points":\([0-9]*\).*/\1/p' | head -1)"
[[ "$points" =~ ^[0-9]+$ ]] || fail "the collector's reply carries no point count: ${reply:0:200}"

if [ "$points" -gt 0 ]; then
  pass "${points} point(s) of ${STREAM} reached the collector in the last ${WINDOW_MINUTES} minutes"
elif [ "$REQUIRE_METRIC" = "1" ]; then
  fail "no point of ${STREAM} reached the collector in the last ${WINDOW_MINUTES} minutes and REQUIRE_METRIC=1 (decision 33.467)"
else
  echo "UNMEASURED: no point of ${STREAM} reached the collector in the last ${WINDOW_MINUTES} minutes. The node may not have run a pass or pushed yet. Rerun with REQUIRE_METRIC=1 once it has."
fi
