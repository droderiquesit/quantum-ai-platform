#!/usr/bin/env bash
# Post-deploy reader for the node's fabric discovery (R12-FABRIC-10016, decisions
# 33.125 and 33.501): after the SRV settings are written, the node must have
# taken the broker's endpoint from the SRV record, not from its configured URL.
# A setting the node accepts and then never uses is a lookup that silently falls
# to the last rung, and the last rung looks identical from outside.
#
# It runs ON THE NODE, over IAP SSH, read-only: one read of the node's own
# /metrics. The node records `qip_fabric_address_source{source="srv|cached|configured"}`
# as a gauge, 1 for the rung in force and 0 for the others.
#
#   PROJECT=<id> ZONE=<zone> INSTANCE=<node vm> scripts/post-deploy/fabric-srv-source.sh
#
# Exit status:
#   srv is 1                       ok.
#   the series is absent           UNMEASURED, exit 0: no node has started a fabric link yet, or the
#                                  node has no broker. REQUIRE_SRV=1 turns it into a failure.
#   configured or cached is 1      FAIL when REQUIRE_SRV=1; otherwise UNMEASURED with the rung named,
#                                  because a node booted before the zone existed is on the last rung
#                                  until it restarts.
#   the node unreachable           FAIL.
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id}"
: "${ZONE:?set ZONE to the zone of the node}"
: "${INSTANCE:?set INSTANCE to the VM name of the node}"
REQUIRE_SRV="${REQUIRE_SRV:-0}"
HEALTH_PORT="${HEALTH_PORT:-8080}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ && "$ZONE" =~ ^[a-z0-9-]+$ && "$INSTANCE" =~ ^[a-z0-9-]+$ ]] || fail "PROJECT, ZONE or INSTANCE is not a plain name"
[[ "$HEALTH_PORT" =~ ^[0-9]{2,5}$ ]] || fail "HEALTH_PORT is not a port"

scrape="$(gcloud compute ssh "$INSTANCE" --project "$PROJECT" --zone "$ZONE" --tunnel-through-iap \
  --command "curl -sf --max-time 10 localhost:${HEALTH_PORT}/metrics" --quiet)" \
  || fail "the node ${INSTANCE} could not be reached over IAP SSH, or its /metrics did not answer"

value() { # source -> the gauge's value, empty when the series is absent
  printf '%s\n' "$scrape" | awk -v s="$1" '$1 ~ /^qip_fabric_address_source\{/ && index($1, "source=\"" s "\"") { print $NF; exit }'
}
srv="$(value srv)"
cached="$(value cached)"
configured="$(value configured)"

if [ -z "$srv$cached$configured" ]; then
  [ "$REQUIRE_SRV" = 1 ] && fail "qip_fabric_address_source is absent: the node has no fabric link"
  echo "UNMEASURED: qip_fabric_address_source is absent (no fabric link yet, or no broker declared)"
  exit 0
fi
if [ "${srv%.*}" = 1 ]; then
  pass "the node took the fabric endpoint from the broker's SRV record"
  exit 0
fi
rung="configured"
[ "${cached%.*}" = 1 ] && rung="cached"
if [ "$REQUIRE_SRV" = 1 ]; then
  fail "the node is on the ${rung} rung, not the SRV record: the zone does not answer it, or the node booted before the zone existed and has not restarted"
fi
echo "UNMEASURED: the node is on the ${rung} rung, not the SRV record (restart it after the zone exists, then run again with REQUIRE_SRV=1)"
