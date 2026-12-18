#!/usr/bin/env bash
# Post-deploy check for the ledger's declared objectives (R12-OBS-9162):
# every series a ledger objective is judged on has reached the collector the
# deployed qip-ledgerd drains to. Read-only: it POSTs one search to the
# collector and changes nothing.
#
# Why the collector and not the ledger: qip-ledgerd's /metrics is served on
# mutual TLS with a workload certificate whose key lives in the process, so a
# person on the machine cannot curl it. The series that leave the process
# leave through the OpenObserve drain (qip_ledgerd::openobserve), which is
# the only collection path a Compute Engine ledger has, and the one
# `tests/slo_export.rs` proves carries them. The check therefore asks the
# collector, and it fails closed: a stream with no row in the window is
# named, because "the ledger is healthy" and "nothing reached the
# collector" read the same on a chart that has no data.
#
# Series (each a name qip-ledgerd records; qip-acceptance's
# post_deploy_scripts suite fails if one here is not the recorder's):
#   commit objective        qip_ledger_commits_total, qip_ledger_commit_latency_ms
#   outcome-to-ledger lag   qip_ledger_lag_checks_total
#   mismatch age            qip_ledger_mismatch_age_checks_total
#   abort rate              qip_ledger_commits_total
#
# Usage:
#   QIP_OPENOBSERVE_URL=<collector base url> QIP_OPENOBSERVE_ORG=<org> \
#   CREDENTIAL_FILE=<path to the collector authorization header value> \
#   WINDOW_MINUTES=60 scripts/post-deploy/ledger-slo.sh
#
# Exit status: 0 when every series has rows, 1 on the first that has none.
set -euo pipefail

: "${QIP_OPENOBSERVE_URL:?set QIP_OPENOBSERVE_URL to the collector the ledger drains to}"
: "${QIP_OPENOBSERVE_ORG:?set QIP_OPENOBSERVE_ORG to the collector organisation}"
: "${CREDENTIAL_FILE:?set CREDENTIAL_FILE to a file holding the authorization header value}"
WINDOW_MINUTES="${WINDOW_MINUTES:-60}"

SERIES="qip_ledger_commits_total qip_ledger_commit_latency_ms qip_ledger_lag_checks_total qip_ledger_mismatch_age_checks_total"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

[ -r "$CREDENTIAL_FILE" ] || fail "$CREDENTIAL_FILE is not readable"
now_us=$(( $(date +%s) * 1000000 ))
start_us=$(( now_us - WINDOW_MINUTES * 60 * 1000000 ))

rows_of() { # series
  curl -sf --max-time 20 -X POST \
    -H "Authorization: $(cat "$CREDENTIAL_FILE")" -H 'Content-Type: application/json' \
    "${QIP_OPENOBSERVE_URL}/api/${QIP_OPENOBSERVE_ORG}/_search?type=metrics" \
    -d "{\"query\":{\"sql\":\"SELECT COUNT(*) AS n FROM \\\"$1\\\"\",\"start_time\":${start_us},\"end_time\":${now_us}}}" \
    | sed -n 's/.*"n":\([0-9][0-9]*\).*/\1/p' | head -n 1
}

for series in $SERIES; do
  rows="$(rows_of "$series")" || fail "$series: the collector did not answer"
  [ -n "$rows" ] && [ "$rows" -gt 0 ] \
    || fail "$series has no rows in the last ${WINDOW_MINUTES} minutes: the objective it measures reads unmeasured at the collector"
  pass "$series: $rows rows"
done
