#!/usr/bin/env bash
# Run manifest-round-trip.sh from the operator's machine against the egress
# proxy of a committed host (R12-DATA-8014, reader round r97).
#
# Why a wrapper. The proxy listens on the loopback of every machine that has
# one (the execution node and the ledger's VM each run the committed Envoy
# bootstrap, whose `gcp` listener is 127.0.0.1:9101 and routes /v1/projects/ to
# Spanner), and nothing else in the environment serves a plaintext proxy
# address. IAP TCP forwarding reaches a VM's internal address and not its
# loopback, so the forward goes over SSH through IAP instead: `-L` binds a local
# port to 127.0.0.1:9101 *on the VM*. manifest-round-trip.sh then runs here,
# where `gcloud` and the `qip` binary are, with QIP_GCP_ENDPOINT pointing at the
# local end of that forward. The request leaves the VM's own Envoy, in the VPC,
# as the identity the script impersonates (the deep brain's service account).
#
# Nothing is written to the VM: the SSH session carries the forward and no
# command, and the access token never leaves this machine (it is read by the
# local `qip` from a private file, as in manifest-round-trip.sh).
#
# Usage:
#   NODE=<instance name> ZONE=<zone> PROJECT=<project> \
#   QIP_BIN=./qip INSTANCE=qip-dev-global DATABASE=positions \
#   DEEPBRAIN_SA=<deep brain service account email> \
#   scripts/post-deploy/manifest-round-trip-via-node.sh
#
# NODE is the execution node (`newyork-1`'s instance) or the ledger's VM
# (`qip-dev-ledgerd`); either serves the same listener. Needs
# roles/iap.tunnelResourceAccessor and compute.instances.get on it, and
# roles/iam.serviceAccountTokenCreator on DEEPBRAIN_SA for the check.
set -euo pipefail

: "${NODE:?set NODE to the instance name of the execution node or the ledger VM}"
: "${ZONE:?set ZONE to the zone of the instance}"
: "${PROJECT:?set PROJECT to the project id}"
REMOTE_PORT=9101
LOCAL_PORT="${LOCAL_PORT:-19101}"
[[ "$LOCAL_PORT" =~ ^[0-9]+$ ]] || { echo "FAIL: LOCAL_PORT must be a port number" >&2; exit 1; }

here="$(cd "$(dirname "$0")" && pwd)"

gcloud compute ssh "$NODE" --zone "$ZONE" --project "$PROJECT" --tunnel-through-iap \
  -- -N -L "${LOCAL_PORT}:127.0.0.1:${REMOTE_PORT}" -o ExitOnForwardFailure=yes &
tunnel=$!
trap 'kill "$tunnel" 2>/dev/null || true' EXIT

for _ in $(seq 1 30); do
  if (exec 3<>"/dev/tcp/127.0.0.1/${LOCAL_PORT}") 2>/dev/null; then
    break
  fi
  kill -0 "$tunnel" 2>/dev/null || { echo "FAIL: the IAP SSH forward to ${NODE} exited" >&2; exit 1; }
  sleep 1
done
(exec 3<>"/dev/tcp/127.0.0.1/${LOCAL_PORT}") 2>/dev/null \
  || { echo "FAIL: nothing answered on the local end of the forward (127.0.0.1:${LOCAL_PORT})" >&2; exit 1; }

QIP_GCP_ENDPOINT="http://127.0.0.1:${LOCAL_PORT}" "$here/manifest-round-trip.sh"
