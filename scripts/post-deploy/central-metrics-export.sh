#!/usr/bin/env bash
# Post-deploy check for the Cloud Monitoring push (R12-OBS-3118, R12-OBS-10057,
# decision 33.464): qip-api and qip-deepbrain on dev have pushed their own
# registries, so the qip_* series exist in Cloud Monitoring as the custom
# descriptors the exporter writes, custom.googleapis.com/qip/<series>, on a
# generic_task resource. Read-only: it lists time series and changes nothing.
#
# Why this is a check and not a claim. The exporter starts only when
# QIP_METRICS_EXPORT_PROJECT is set, and it reaches monitoring.googleapis.com
# only through the loopback Envoy sidecar's /v3/projects/ route. Every part of
# that is committed and tested, and none of it proves a point arrived: the
# first apply of dev, or a wrong location label, or a missing grant, all look
# like a configured exporter until something reads Monitoring back.
#
# qip-fastbrain is deliberately absent. ADR 0024 gives it no egress proxy, so
# it cannot push, and a check that expected its series would fail for a
# reason that is a decision and not a defect.
#
# Series (each a name the binaries record; qip-acceptance's post_deploy_scripts
# suite fails if one here is not a name in qip_observability::metrics::names):
#   qip_cycles_total                   a cycle ran and was counted
#   qip_kill_switch_tripped            the gauge written on every cycle
#   qip_metrics_export_requests_total  the exporter's own request count
# And one that must be ABSENT:
#   qip_metrics_export_failures_total  exists only after a push failed
#
# Not read back here (R12-OBS-10057): two gated central alert policies query
# series that no fresh push has to write yet, so the script marks them
# not-read-back instead of demanding a point:
#   qip_central_outcome_backlog_orders  written by CentralPlane::settle on a
#     settled cell report; needs a deployed cell report
#   qip_belief_brier_score              written in LEARN when an informative
#     evaluation resolves; needs a LEARN cycle with resolved beliefs, then
#     rerun this check. manifest_wiring pins both as marked, not demanded.
#
# Run by a person with roles/monitoring.viewer on the project, after the apply
# that carries the metrics-export patch and after both services have served
# for one export interval.
#
# Usage:
#   PROJECT=<project> WINDOW_MINUTES=30 scripts/post-deploy/central-metrics-export.sh
#
# Exit status: 0 when every series has a point and no failure series has one,
# 1 on the first that does not (named).
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
WINDOW_MINUTES="${WINDOW_MINUTES:-30}"
[[ "$WINDOW_MINUTES" =~ ^[0-9]+$ && "$WINDOW_MINUTES" -ge 1 ]] || { echo "FAIL: WINDOW_MINUTES must be a whole number of minutes" >&2; exit 1; }
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ ]] || { echo "FAIL: PROJECT is not a plain project id" >&2; exit 1; }

PREFIX="custom.googleapis.com/qip/"
SERIES="qip_cycles_total qip_kill_switch_tripped qip_metrics_export_requests_total"
MUST_BE_ABSENT="qip_metrics_export_failures_total"
# Central alert-policy series not read back yet; each is written only by a
# stateful event, named in the comment above. manifest_wiring requires every
# series a gated central policy queries to be in SERIES or in this list.
NOT_READ_BACK="qip_central_outcome_backlog_orders qip_belief_brier_score"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

token="$(gcloud auth print-access-token)" || fail "no access token from gcloud"
end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
start="$(date -u -d "-${WINDOW_MINUTES} minutes" +%Y-%m-%dT%H:%M:%SZ)"

points_of() { # metric-type
  curl -sf --max-time 30 -H "Authorization: Bearer ${token}" -G \
    "https://monitoring.googleapis.com/v3/projects/${PROJECT}/timeSeries" \
    --data-urlencode "filter=metric.type=\"$1\" AND resource.type=\"generic_task\"" \
    --data-urlencode "interval.startTime=${start}" \
    --data-urlencode "interval.endTime=${end}" \
    --data-urlencode "view=HEADERS" \
    | grep -c '"metric"' || true
}

for series in $SERIES; do
  type="${PREFIX}${series}"
  found="$(points_of "$type")" || fail "$type: Cloud Monitoring did not answer"
  if [ "${found:-0}" -ge 1 ]; then
    pass "$type: ${found} time series"
  else
    fail "$type has no time series in the last ${WINDOW_MINUTES} minutes: the exporter is not pushing, or not to this project"
  fi
done

for series in $MUST_BE_ABSENT; do
  type="${PREFIX}${series}"
  found="$(points_of "$type")" || fail "$type: Cloud Monitoring did not answer"
  if [ "${found:-0}" -ge 1 ]; then
    fail "$type has ${found} time series in the last ${WINDOW_MINUTES} minutes: pushes are failing, read its reason label"
  fi
  pass "$type: none in the window"
done

# Named on every run: output that is all "ok" lines reads as the whole set, and
# these two are gated alert policies nothing has proved a point for.
for series in $NOT_READ_BACK; do
  echo "NOT READ BACK: ${PREFIX}${series}: written only by a stateful event, see the comment above"
done
