#!/usr/bin/env bash
# Post-deploy check for the ledger's declared objectives (R12-OBS-9162,
# decision 33.387): every series a ledger objective is judged on has reached
# Cloud Monitoring as the descriptor the Ops Agent's Prometheus receiver
# writes, prometheus.googleapis.com/<series>/<kind>. Read-only: it lists time
# series and changes nothing.
#
# Why Cloud Monitoring and not a collector: the deployed ledger has one
# collection path, the Ops Agent receiver on its loopback metrics listener
# (modules/ledgerd startup template, QIP_LEDGER_METRICS_LISTEN). No
# environment sets QIP_OPENOBSERVE_URL, so a check against OpenObserve could
# only ever fail. It fails closed: a series with no point in the window is
# named, because "the ledger is healthy" and "nothing reached Monitoring" read
# the same on a chart that has no data.
#
# Series and descriptor kind (each a name qip-ledgerd records; qip-acceptance's
# post_deploy_scripts suite fails if one here is not the declaration's):
#   commit objective        qip_ledger_commits_total:counter,
#                           qip_ledger_commit_latency_ms:histogram
#   outcome-to-ledger lag   qip_ledger_lag_checks_total:counter
#   mismatch age            qip_ledger_mismatch_age_checks_total:counter
#   abort rate              qip_ledger_commits_total:counter
#
# Run by a person with roles/monitoring.viewer on the project.
#
# Usage:
#   PROJECT=<project> WINDOW_MINUTES=60 scripts/post-deploy/ledger-slo.sh
#
# Exit status: 0 when every series has a point, 1 on the first that has none.
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
WINDOW_MINUTES="${WINDOW_MINUTES:-60}"
[[ "$WINDOW_MINUTES" =~ ^[0-9]+$ && "$WINDOW_MINUTES" -ge 1 ]] || { echo "FAIL: WINDOW_MINUTES must be a whole number of minutes" >&2; exit 1; }
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ ]] || { echo "FAIL: PROJECT is not a plain project id" >&2; exit 1; }

SERIES="qip_ledger_commits_total:counter qip_ledger_commit_latency_ms:histogram qip_ledger_lag_checks_total:counter qip_ledger_mismatch_age_checks_total:counter"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

token="$(gcloud auth print-access-token)" || fail "no access token from gcloud"
end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
start="$(date -u -d "-${WINDOW_MINUTES} minutes" +%Y-%m-%dT%H:%M:%SZ)"

points_of() { # metric-type
  curl -sf --max-time 30 -H "Authorization: Bearer ${token}" -G \
    "https://monitoring.googleapis.com/v3/projects/${PROJECT}/timeSeries" \
    --data-urlencode "filter=metric.type=\"$1\"" \
    --data-urlencode "interval.startTime=${start}" \
    --data-urlencode "interval.endTime=${end}" \
    --data-urlencode "view=HEADERS" \
    | grep -c '"metric"' || true
}

for entry in $SERIES; do
  series="${entry%%:*}"
  kind="${entry##*:}"
  type="prometheus.googleapis.com/${series}/${kind}"
  found="$(points_of "$type")" || fail "$type: Cloud Monitoring did not answer"
  [ "${found:-0}" -ge 1 ] \
    || fail "$type has no time series in the last ${WINDOW_MINUTES} minutes: the objective it measures reads unmeasured in Cloud Monitoring"
  pass "$type: ${found} time series"
done
