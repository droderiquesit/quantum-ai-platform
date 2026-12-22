#!/usr/bin/env bash
# Post-deploy check for the desk's shippers (R12-FABRIC-1027, decisions 33.475,
# 33.490, 33.492, 33.512, 33.520): after the apply that sets `desk_ships_to_fabric`,
# qip-fastbrain and qip-deepbrain, the two services with a path to the broker's
# service address, have shipped the desk's records to the broker. Read-only: it
# reads the broker's own `/metrics` on the broker machine, over IAP SSH.
#
# Why the broker and not the brains. Both brains are `INGRESS_TRAFFIC_INTERNAL_ONLY`
# with no run.invoker granted to an operator (decision 33.520 grants none and opens
# no ingress), so a request to their run.app address from an operator's shell is
# refused whether or not they ship, and a check built on it fails when shipping
# works. The broker already counts what it accepted, by who sent it:
# `qip_event_fabric_produce_total{identity,outcome}`, the identity being a row of
# the committed identity table (decision 33.268), so the label has the table's
# cardinality. The two identities are the produce grants of
# `infrastructure/event-fabric/desk-operations.stream.json`, and a test holds this
# script's list to them. qip-api is not one of them: it has no sanctioned path to
# control-fabric and keeps its NOT SHIPPED line.
#
# Three answers per identity:
#   ok          at least one produce accepted (`outcome="success"`)
#   UNMEASURED  none accepted yet and none refused. Not a failure (exit 0): a
#               desk that has booked nothing has nothing to ship, and a check that
#               fails before the first record blames the pipeline for the calendar.
#               REQUIRE_CLIENTS=1 turns it into one.
#   FAIL        produces refused and none accepted (the broker answered and said no),
#               or the broker could not be read at all: ssh failed, `/metrics` did
#               not answer, or it answered with no produce series of any identity
#               and no `qip_event_fabric_` series at all (not a fabricd).
#
# The port is the broker module's `health_port` (default 9201), on loopback, the
# one `QIP_EVENT_FABRIC_HEALTH_LISTEN` names in the broker's startup template.
#
# Usage:
#   PROJECT=<project> ZONE=<broker zone> INSTANCE=<broker vm> [HEALTH_PORT=9201] \
#     [REQUIRE_CLIENTS=1] scripts/post-deploy/fabric-service-clients.sh
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ZONE:?set ZONE to the zone of the broker machine}"
: "${INSTANCE:?set INSTANCE to the VM name of the broker machine}"
HEALTH_PORT="${HEALTH_PORT:-9201}"
REQUIRE_CLIENTS="${REQUIRE_CLIENTS:-0}"
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ && "$ZONE" =~ ^[a-z0-9-]+$ && "$INSTANCE" =~ ^[a-z0-9-]+$ ]] || { echo "FAIL: PROJECT, ZONE or INSTANCE is not a plain name" >&2; exit 1; }
[[ "$HEALTH_PORT" =~ ^[0-9]{4,5}$ ]] || { echo "FAIL: HEALTH_PORT is not a port" >&2; exit 1; }

# The desk's two produce identities, as the committed fragment grants them.
IDENTITIES="reflex:desk reflex:desk-deep"
SERIES="qip_event_fabric_produce_total"

fail() { echo "FAIL: $*" >&2; exit 1; }

body="$(gcloud compute ssh "$INSTANCE" --project "$PROJECT" --zone "$ZONE" --tunnel-through-iap --quiet \
  --command "curl -sf --max-time 10 http://127.0.0.1:${HEALTH_PORT}/metrics")" \
  || fail "the broker ${INSTANCE} could not be read: ssh or /metrics on 127.0.0.1:${HEALTH_PORT} did not answer"
printf '%s\n' "$body" | grep -q '^qip_event_fabric_' \
  || fail "the broker ${INSTANCE} answered with no qip_event_fabric_ series: this is not a fabricd's /metrics"

count() { # identity outcome
  printf '%s\n' "$body" | awk -v series="$SERIES" -v id="identity=\"$1\"" -v out="outcome=\"$2\"" \
    'index($1, series "{") == 1 && index($1, id) && index($1, out) { s += $2 } END { print s + 0 }'
}

unmeasured=0
for identity in $IDENTITIES; do
  accepted="$(count "$identity" success)"
  refused="$(count "$identity" refused)"
  if [ "${accepted%.*}" -ge 1 ]; then
    echo "ok: the broker accepted ${accepted} produce request(s) from ${identity}"
  elif [ "${refused%.*}" -ge 1 ]; then
    fail "the broker refused ${refused} produce request(s) from ${identity} and accepted none: its grant, its stream or its key scope is wrong"
  else
    echo "UNMEASURED: the broker has accepted no produce request from ${identity} yet"
    unmeasured=1
  fi
done

if [ "$unmeasured" = "1" ] && [ "$REQUIRE_CLIENTS" = "1" ]; then
  fail "a shipper is unmeasured and REQUIRE_CLIENTS=1"
fi
exit 0
