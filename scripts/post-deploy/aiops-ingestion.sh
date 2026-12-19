#!/usr/bin/env bash
# Post-deploy ingestion check for the OTLP collector (R12-OBS-7115,
# R12-OBS-10089; ADR 0156 5.6, decision 33.193). Run by a person after the
# release acts: the collector wiring patch applied, QIP_OPENOBSERVE_URL set
# with its region and cell on at least two binaries, and a deploy. Read-only:
# one search against the collector's API. It changes nothing.
#
# What it proves, and what it does not. Every drain stamps `qip.region`,
# `qip.cell` and `service.name` on what it exports and appends one series,
# `qip_entity_signal_series`, valued at the number of its series in each of the
# five signal classes (qip-observability's `deployment` module). This script
# asks the collector what arrived for one region and cell, and passes only if:
#
#   1. all five classes arrived with a nonzero count from some binary, and
#   2. at least MIN_SERVICES distinct binaries (default 2) reported a nonzero
#      count in some class under that region and cell.
#
# A single binary that covers all five classes fails (2): the row is one graph
# across the platform, not one process's own metrics. STRICT=1 additionally
# requires every reporting binary to cover all five, which no binary can today
# (qip-edge-node holds no model-health series), so it is off by default and the
# proposed ruling is recorded in the lane file.
#
# The field names below are OpenObserve's flattening of the OTLP attribute keys
# (dots to underscores). They are read from the collector's documented
# behaviour, not from a running one; the first run on a deployment is what
# confirms them, and a wrong name fails closed (no rows, so no class).
#
# Usage:
#   COLLECTOR_URL=https://collector.example ORG=qip REGION=us-east4 CELL=central \
#   AUTHORIZATION_FILE=/path/to/header-line scripts/post-deploy/aiops-ingestion.sh
#
# AUTHORIZATION_FILE holds one curl header line (`Authorization: Basic ...`);
# the credential is never taken from the environment. Exit status: 0 when every
# check passed, 1 on the first failure (named).
set -euo pipefail

: "${COLLECTOR_URL:?set COLLECTOR_URL to the collector base URL}"
: "${ORG:?set ORG to the OpenObserve organisation}"
: "${REGION:?set REGION to the deployment key region}"
: "${CELL:?set CELL to the deployment key cell}"
WINDOW_MINUTES="${WINDOW_MINUTES:-15}"
MIN_SERVICES="${MIN_SERVICES:-2}"
STRICT="${STRICT:-0}"
STREAM="qip_entity_signal_series"
CLASSES="infrastructure application data_quality model_health trading_behaviour"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

# The values go into SQL text; refuse anything that is not a plain name rather
# than escaping it.
safe() { [[ "$2" =~ ^[A-Za-z0-9._-]+$ ]] || fail "$1 ${2:-<empty>} is not a plain name"; }
safe REGION "$REGION"
safe CELL "$CELL"
safe ORG "$ORG"
[[ "$WINDOW_MINUTES" =~ ^[0-9]+$ && "$WINDOW_MINUTES" -ge 1 ]] || fail "WINDOW_MINUTES must be a whole number of minutes"
[[ "$MIN_SERVICES" =~ ^[0-9]+$ && "$MIN_SERVICES" -ge 2 ]] \
  || fail "MIN_SERVICES must be at least 2: one binary is not a platform graph"

headers=(--header "content-type: application/json")
if [ -n "${AUTHORIZATION_FILE:-}" ]; then
  [ -r "$AUTHORIZATION_FILE" ] || fail "AUTHORIZATION_FILE ${AUTHORIZATION_FILE} is not readable"
  headers+=(--header "@${AUTHORIZATION_FILE}")
fi

now_us=$(($(date +%s) * 1000000))
start_us=$((now_us - WINDOW_MINUTES * 60 * 1000000))
sql="SELECT service_name, qip_signal_class, MAX(value) AS series FROM \"${STREAM}\" WHERE qip_region = '${REGION}' AND qip_cell = '${CELL}' GROUP BY service_name, qip_signal_class"
request="$(jq -n --arg sql "$sql" --argjson start "$start_us" --argjson end "$now_us" \
  '{query: {sql: $sql, start_time: $start, end_time: $end, from: 0, size: 1000}}')"

response="$(curl -sf --max-time 30 "${headers[@]}" --data "$request" \
  "${COLLECTOR_URL%/}/api/${ORG}/_search?type=metrics")" \
  || fail "the collector did not answer a search at ${COLLECTOR_URL}"

echo "$response" | jq -e '.hits | type == "array"' >/dev/null \
  || fail "the collector's answer has no hits array; the stream or the API shape is not what this script reads"

# Rows with a nonzero count: a class reported as zero is a binary saying it has
# nothing there, and counts as absent.
rows="$(echo "$response" | jq -c '[.hits[] | select((.series | tonumber) > 0) | {service: .service_name, class: .qip_signal_class}]')"

for class in $CLASSES; do
  echo "$rows" | jq -e --arg c "$class" 'any(.[]; .class == $c)' >/dev/null \
    || fail "no binary reported a nonzero ${class} series under region ${REGION} cell ${CELL}"
done
pass "all five signal classes arrived under ${REGION}/${CELL}"

services="$(echo "$rows" | jq -r '[.[].service] | unique | .[]')"
count="$(echo "$rows" | jq '[.[].service] | unique | length')"
[ "$count" -ge "$MIN_SERVICES" ] \
  || fail "only ${count} binary reported under ${REGION}/${CELL} (${services:-none}); at least ${MIN_SERVICES} are required, so this is one process's metrics and not one graph"
pass "${count} binaries reported under ${REGION}/${CELL}: $(echo "$services" | tr '\n' ' ')"

for service in $services; do
  covered="$(echo "$rows" | jq -r --arg s "$service" '[.[] | select(.service == $s) | .class] | unique | join(",")')"
  echo "  ${service}: ${covered}"
  if [ "$STRICT" = "1" ]; then
    for class in $CLASSES; do
      case ",${covered}," in *",${class},"*) ;; *) fail "STRICT: ${service} reported no ${class} series" ;; esac
    done
  fi
done
echo "aiops ingestion post-deploy check: passed"
