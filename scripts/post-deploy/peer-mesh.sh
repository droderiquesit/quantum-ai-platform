#!/usr/bin/env bash
# Post-deploy check for the dev peer mesh (R12-MESH-1018, 1072, 1073, 1074,
# 1075, 1166, 1190, 5052, 5065, 5069, 1010, 10112), run by a person after the
# release acts: the peer-mesh protected patch applied, chicago-1's hold
# released, and infra.yml up on dev. Read-only: it lists instances, reads
# each node's /health and /metrics over IAP SSH, and sends one plaintext
# probe to a TLS port. It changes nothing.
#
# Every key read from /health is one qip-edge-node serves in its peer-mesh
# body (scheduler.rs, DecisionLoop::health_body). qip-edge-node's
# health_keys test and qip-acceptance's post_deploy_scripts suite read this
# file and fail if a key here is not served.
#
# Usage:
#   PROJECT=algorik-qip-dev ENVIRONMENT=dev \
#   NODES="newyork-1:us-east4-a:10.67.0.10 chicago-1:us-central1-a:10.68.0.10" \
#   scripts/post-deploy/peer-mesh.sh
#
# Exit status: 0 when every check passed, 1 on the first failure (named).
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ENVIRONMENT:?set ENVIRONMENT, e.g. dev}"
: "${NODES:?set NODES to cell:zone:front_address entries, space-separated}"
HEALTH_PORT="${HEALTH_PORT:-8080}"
PEER_PORT="${PEER_PORT:-7441}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

node_ssh() { # zone instance command
  gcloud compute ssh "$2" --project "$PROJECT" --zone "$1" --tunnel-through-iap \
    --command "$3" --quiet
}

for entry in $NODES; do
  IFS=: read -r cell zone front <<<"$entry"
  prefix="qip-${ENVIRONMENT}-exec-${cell}"

  # R12-MESH-1073: the group runs exactly one machine, and it holds the
  # reserved front address on nic0.
  mapfile -t rows < <(gcloud compute instances list --project "$PROJECT" \
    --filter="name~^${prefix}-[a-z0-9]+$ AND zone:${zone}" \
    --format='value(name,networkInterfaces[0].networkIP)')
  [ "${#rows[@]}" -eq 1 ] || fail "${cell}: ${#rows[@]} machines named ${prefix}-*; the group must run exactly one"
  read -r instance ip <<<"${rows[0]}"
  [ "$ip" = "$front" ] || fail "${cell}: ${instance} holds ${ip}, not its front address ${front}"
  pass "${cell}: ${instance} holds ${front}"

  health="$(node_ssh "$zone" "$instance" "curl -sf localhost:${HEALTH_PORT}/health")"
  echo "$health" | jq -e '.peer_mesh.sent != null' >/dev/null \
    || fail "${cell}: /health serves no peer-mesh body; the mesh is not configured or not spawned"

  # R12-MESH-1018, 1072, 1075: frames cross both ways and the bound peer's
  # frames are admitted. On a healthy pair the endpoint refuses nothing: the
  # committed configuration sends edge states and clock probes only, none of
  # which a correctly bound peer has cause to refuse. A refusal count that
  # grows is the sender_mismatch defect or a forged frame.
  echo "$health" | jq -e '.peer_mesh.sent > 0' >/dev/null || fail "${cell}: nothing sent to its peer"
  echo "$health" | jq -e '.peer_mesh.received > 0' >/dev/null || fail "${cell}: nothing received from its peer"
  echo "$health" | jq -e '.peer_mesh.edge_states_held >= 1' >/dev/null \
    || fail "${cell}: holds no peer edge state; the peer's frames were not applied"
  echo "$health" | jq -e '.peer_mesh.refusals == 0' >/dev/null \
    || fail "${cell}: refused $(echo "$health" | jq '.peer_mesh.refusals') frame(s) from an authenticated peer"
  pass "${cell}: sent, received and applied its peer's state with no refusal"

  # R12-MESH-1190: the round trip is measured and served from the node's own
  # scrape.
  echo "$health" | jq -e '.peer_mesh.clocks_measured >= 1' >/dev/null || fail "${cell}: no peer clock measured"
  metrics="$(node_ssh "$zone" "$instance" "curl -sf localhost:${HEALTH_PORT}/metrics")"
  rtt="$(echo "$metrics" | awk '/^qip_edge_peer_round_trip_ms\{/ {print $2; exit}')"
  # A number, then above zero: awk compares a non-numeric string as a
  # string, and "abc" > 0 holds there.
  if ! [[ "$rtt" =~ ^[0-9]+(\.[0-9]+)?([eE][-+]?[0-9]+)?$ ]] \
    || ! awk -v v="$rtt" 'BEGIN{exit !(v + 0 > 0)}'; then
    fail "${cell}: qip_edge_peer_round_trip_ms is absent, not a number or not positive (${rtt:-absent})"
  fi
  pass "${cell}: round trip ${rtt} ms served"

  # R12-MESH-1166: with the venue seeded from the committed tape and the
  # clock bound written under decisions 33.336 and 33.353, the epoch figures
  # are judged on each node. A node that offers no book, or whose bound
  # refuses the crossing, originates nothing and fails here rather than
  # printing a zero nobody reads.
  echo "$health" | jq -e '.peer_mesh.cycles_originated >= 1' >/dev/null \
    || fail "${cell}: .peer_mesh.cycles_originated is below 1; no epoch was originated"
  echo "$health" | jq -e '.peer_mesh.reservations >= 1' >/dev/null \
    || fail "${cell}: .peer_mesh.reservations is below 1; no leg was reserved"
  echo "$health" | jq -e '.peer_mesh.fires >= 1' >/dev/null \
    || fail "${cell}: .peer_mesh.fires is below 1; no epoch fired"
  echo "$health" | jq -e '.peer_mesh.fills >= 1' >/dev/null \
    || fail "${cell}: .peer_mesh.fills is below 1; no leg filled"
  echo "$health" | jq -e '.peer_mesh.unwinds >= 1' >/dev/null \
    || fail "${cell}: .peer_mesh.unwinds is below 1; no cycle unwound"
  pass "${cell}: originated, reserved, fired, filled and unwound at least one epoch"
done

# R12-MESH-1072: an unauthenticated peer is refused. From the first node,
# plaintext to the second's front: a TLS listener answers with nothing or a
# TLS alert record (first byte 0x15), never with a frame.
read -r first_cell first_zone _ <<<"$(echo "$NODES" | awk '{print $1}' | tr ':' ' ')"
second_front="$(echo "$NODES" | awk '{print $2}' | cut -d: -f3)"
first_instance="$(gcloud compute instances list --project "$PROJECT" \
  --filter="name~^qip-${ENVIRONMENT}-exec-${first_cell}-[a-z0-9]+$" --format='value(name)' | head -1)"
reply="$(node_ssh "$first_zone" "$first_instance" \
  "timeout 3 bash -c 'exec 3<>/dev/tcp/${second_front}/${PEER_PORT}; printf \"\\x00\\x00\\x00\\x02{}\" >&3; head -c 1 <&3 | od -An -tx1' || true")"
reply="$(echo "$reply" | tr -d ' \n')"
case "$reply" in
  ""|15) pass "plaintext to ${second_front}:${PEER_PORT} was refused (${reply:-closed})" ;;
  *) fail "plaintext to ${second_front}:${PEER_PORT} was answered with byte 0x${reply}; the listener is not requiring TLS" ;;
esac
echo "peer mesh post-deploy check: passed"
