#!/usr/bin/env bash
# Post-deploy check for the execution node's ledger-lag halt (R12-RES-10127,
# decisions 33.458 and 33.470): what each node's own /metrics says about
# qip_edge_halted{source="ledger_lag"}. Read-only: it lists instances and reads
# each node's /metrics over IAP SSH, as peer-mesh.sh does, and changes nothing.
#
# The series is written only on a cell the node has told where the ledger's
# metrics listener is (QIP_LEDGER_METRICS_URL) and only once the decision turn
# has applied a reading. So a node that has not yet run a turn, or one built
# without the address, has no such series. That is UNMEASURED and exits 0:
# absent is not zero, and a reading nobody took says nothing about the ledger.
# A series at 1 means the cell is held, either because the ledger trails past
# the ceiling or because the node cannot read it (stale or a failed scrape); the
# node's journal names which under the `ledger_lag` gate. It is reported, and
# fails only under REQUIRE=1, the setting for after the ledger and the node have
# both been up long enough that a held cell is a fault and not a start.
#
# Usage:
#   PROJECT=<project> ENVIRONMENT=dev scripts/post-deploy/ledger-lag-halt.sh
#   REQUIRE=1 PROJECT=<project> ENVIRONMENT=dev scripts/post-deploy/ledger-lag-halt.sh
#
# Exit status: 0 when every node reads 0 or is UNMEASURED (or reads 1 without
# REQUIRE=1), 1 when no node exists, a node cannot be read, or one reads 1
# under REQUIRE=1.
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ENVIRONMENT:?set ENVIRONMENT, e.g. dev}"
HEALTH_PORT="${HEALTH_PORT:-8080}"
REQUIRE="${REQUIRE:-0}"
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ ]] || { echo "FAIL: PROJECT is not a plain project id" >&2; exit 1; }
[[ "$ENVIRONMENT" =~ ^[a-z][a-z0-9-]*$ ]] || { echo "FAIL: ENVIRONMENT is not a plain name" >&2; exit 1; }
[[ "$HEALTH_PORT" =~ ^[0-9]+$ ]] || { echo "FAIL: HEALTH_PORT is not a port number" >&2; exit 1; }

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

# One row per execution node: name, zone. `component=execution-node` is the
# label only the node's own instances carry.
mapfile -t nodes < <(gcloud compute instances list --project "$PROJECT" \
  --filter="labels.component=execution-node AND name~^qip-${ENVIRONMENT}-exec-" \
  --format='value(name,zone.basename())')
[ "${#nodes[@]}" -ge 1 ] || fail "no execution node in ${PROJECT} for ${ENVIRONMENT}; none is deployed, so there is nothing to read"

for row in "${nodes[@]}"; do
  read -r instance zone <<<"$row"
  metrics="$(gcloud compute ssh "$instance" --project "$PROJECT" --zone "$zone" --tunnel-through-iap \
    --command "curl -sf localhost:${HEALTH_PORT}/metrics" --quiet)" \
    || fail "${instance}: /metrics could not be read over IAP SSH"
  value="$(printf '%s\n' "$metrics" | awk '/^qip_edge_halted\{/ && /source="ledger_lag"/ {print $NF; exit}')"
  case "$value" in
    "")
      echo "UNMEASURED: ${instance} serves no qip_edge_halted{source=\"ledger_lag\"}: it has run no decision turn since it was told where the ledger is, or it was told nothing (QIP_LEDGER_METRICS_URL unset). Not a pass: nothing has read the ledger."
      ;;
    0 | 0.0 | 0.00)
      pass "${instance}: not held on the ledger"
      ;;
    1 | 1.0 | 1.00)
      if [ "$REQUIRE" = "1" ]; then
        fail "${instance}: held on the ledger (qip_edge_halted{source=\"ledger_lag\"} is 1); read the ledger_lag refusal in the node's journal for whether the ledger is behind or the node cannot read it"
      fi
      echo "HELD: ${instance} reads qip_edge_halted{source=\"ledger_lag\"} 1. Reported, not failed; rerun with REQUIRE=1 once the ledger and the node have both been up long enough to be judged."
      ;;
    *)
      fail "${instance}: qip_edge_halted{source=\"ledger_lag\"} reads '${value}', which is not 0 or 1"
      ;;
  esac
done
echo "ledger-lag post-deploy check finished"
