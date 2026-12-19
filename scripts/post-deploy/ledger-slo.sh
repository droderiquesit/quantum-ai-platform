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
# An idle ledger commits nothing, so the two commit series (a counter and a
# histogram written only when a delivery is applied) may be absent from a
# window in which the ledger was scraped and had nothing to apply. That case is
# told apart from "nothing reached Monitoring" by the lag-check counter, which
# the consumer writes on every poll whether or not a record arrived (the empty
# poll records a lag of zero: docs/blueprint/lanes/
# wave1204-B133-R12-OBS-9162-ledgerd-idle-lag-apps.patch, which must be applied
# for an idle ledger to have the series; before it the counter moved only when
# a batch arrived) and which is checked first and may never be absent: by the
# time a commit series is judged
# the scrape is known to work, and an absent commit series is reported as UNMEASURED
# (the objective has not been exercised, which is not the objective being met)
# and does not fail. REQUIRE_COMMITS=1 turns that report into a failure, and is
# the setting for after a delivery has been committed. A ledger whose lag checks
# are absent is not idle but unscraped, and fails in both modes.
#
# Exit status: 0 when every series has a point (or is reported unmeasured as
# above), 1 on the first that has none.
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
WINDOW_MINUTES="${WINDOW_MINUTES:-60}"
[[ "$WINDOW_MINUTES" =~ ^[0-9]+$ && "$WINDOW_MINUTES" -ge 1 ]] || { echo "FAIL: WINDOW_MINUTES must be a whole number of minutes" >&2; exit 1; }
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ ]] || { echo "FAIL: PROJECT is not a plain project id" >&2; exit 1; }

SERIES="qip_ledger_lag_checks_total:counter qip_ledger_mismatch_age_checks_total:counter qip_ledger_commits_total:counter qip_ledger_commit_latency_ms:histogram"
# Written only when a delivery is applied; see the header.
IDLE_ABSENT="qip_ledger_commits_total qip_ledger_commit_latency_ms"
REQUIRE_COMMITS="${REQUIRE_COMMITS:-0}"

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
  if [ "${found:-0}" -ge 1 ]; then
    pass "$type: ${found} time series"
    continue
  fi
  case " $IDLE_ABSENT " in
    *" $series "*)
      if [ "$REQUIRE_COMMITS" != "1" ]; then
        echo "UNMEASURED: $type has no time series in the last ${WINDOW_MINUTES} minutes, and the lag checks, read first, reached Monitoring: the ledger is scraped and committed nothing. The commit objective is not met by this; rerun with REQUIRE_COMMITS=1 once a delivery has been committed."
        continue
      fi
      ;;
  esac
  fail "$type has no time series in the last ${WINDOW_MINUTES} minutes: the objective it measures reads unmeasured in Cloud Monitoring"
done
