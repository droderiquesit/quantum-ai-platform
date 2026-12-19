#!/usr/bin/env bash
# Post-deploy reader for the Network Connectivity Center hubs (R12-GCP-8056,
# 8057, 8058; decisions 33.174, 33.482, 33.467): the star hub is a STAR with a
# center spoke and at least one edge, and the latency hub is a MESH of at least
# two spokes, one per region. A hub nobody reads back is a topology nobody knows
# is the one that was planned.
#
# Read-only: it lists hubs and spokes and never creates, updates or removes one.
# Run by a person after the owner's `infra.yml` plan and apply for the
# environment, with the operator's own gcloud login:
#
#   PROJECT=<id> ENVIRONMENT=dev scripts/post-deploy/ncc-hubs.sh
#
# Before the apply there is no hub and the answer is UNMEASURED, exit 0: no spoke
# is named in any environment until the dev tfvars patch is applied, and the
# absence of a hub is not a pass. REQUIRE_NCC=1 turns that into a failure; the
# release step sets it only after the spokes patch and the apply (decision
# 33.467).
#
# Exit status: 0 when the hubs read as planned (or UNMEASURED without the
# switch), 1 on any failure, named.
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id}"
: "${ENVIRONMENT:?set ENVIRONMENT, e.g. dev}"
REQUIRE_NCC="${REQUIRE_NCC:-0}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

hubs="$(gcloud network-connectivity hubs list --project "$PROJECT" \
  --filter "name~/qip-${ENVIRONMENT}-(services|latency)\$" \
  --format 'value(name.basename(),presetTopology)')" || fail "the hubs cannot be listed"

if [ -z "$hubs" ]; then
  if [ "$REQUIRE_NCC" = "1" ]; then
    fail "no qip-${ENVIRONMENT} hub exists and REQUIRE_NCC=1 (decision 33.467)"
  fi
  echo "UNMEASURED: no qip-${ENVIRONMENT}-services or qip-${ENVIRONMENT}-latency hub exists. No environment names a spoke until the dev spokes patch is applied. Rerun with REQUIRE_NCC=1 after the apply."
  exit 0
fi

topology_of() { printf '%s\n' "$hubs" | awk -v n="qip-${ENVIRONMENT}-$1" '$1==n {print $2}'; }

spokes_of() { # hub
  gcloud network-connectivity spokes list --project "$PROJECT" --global \
    --filter "hub~/hubs/$1\$" --format 'value(name.basename(),group.basename())' \
    || fail "the spokes of $1 cannot be listed"
}

services="$(topology_of services)"
if [ -n "$services" ]; then
  [ "$services" = "STAR" ] || fail "qip-${ENVIRONMENT}-services is ${services}, not STAR"
  rows="$(spokes_of "qip-${ENVIRONMENT}-services")"
  centers="$(printf '%s\n' "$rows" | awk '$2=="center"' | wc -l | tr -d ' ')"
  edges="$(printf '%s\n' "$rows" | awk '$2=="edge"' | wc -l | tr -d ' ')"
  [ "$centers" -ge 1 ] || fail "the star hub has no center spoke: every edge would reach every other directly"
  [ "$edges" -ge 1 ] || fail "the star hub has no edge spoke"
  pass "qip-${ENVIRONMENT}-services is a STAR with ${centers} center and ${edges} edge spoke(s)"
fi

latency="$(topology_of latency)"
if [ -n "$latency" ]; then
  [ "$latency" = "MESH" ] || fail "qip-${ENVIRONMENT}-latency is ${latency}, not MESH"
  count="$(spokes_of "qip-${ENVIRONMENT}-latency" | sed '/^$/d' | wc -l | tr -d ' ')"
  [ "$count" -ge 2 ] || fail "the latency mesh has ${count} spoke(s); a mesh joins at least two regions"
  pass "qip-${ENVIRONMENT}-latency is a MESH of ${count} spokes"
fi
