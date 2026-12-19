#!/usr/bin/env bash
# Post-deploy check for the execution node's journal disk (R12-FINOPS-8040):
# the disk is a Hyperdisk, and the snapshot schedule is on it. Read-only:
# `gcloud compute disks list` and `describe`, under the caller's own
# credential. Run after `infra.yml up` has built a node (decision 33.192) and
# the baked image carrying the NVME guest-OS feature (33.143) has booted it.
#
# Why both halves: a C4 machine boots from Hyperdisk only, and Compute Engine
# refuses the image without the NVME feature at apply; and a schedule not on
# the disk covers nothing. The schedule is attached by the instance template's
# disk block (modules/execution-node `journal_snapshot_policy`), so no command
# is run per replaced disk; this proves the attachment held on the real disk
# rather than trusting the plan.
#
# Usage:
#   PROJECT=algorik-qip-dev REGION=us-east4 ENVIRONMENT=dev \
#     scripts/post-deploy/verify-node-disk.sh
# Exit 0 only when at least one journal disk exists and every one holds both.
set -euo pipefail

: "${PROJECT:?PROJECT is required}"
: "${REGION:?REGION is required}"
: "${ENVIRONMENT:?ENVIRONMENT is required}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

# One row per node journal disk: name, zone. `qip_journal=true` is the label
# modules/backup's schedule is named for, but modules/ledgerd's archive disk
# (pd-balanced, no schedule) and modules/event-fabric-broker's journal disks
# carry it too, so filtering on it alone made this script exit 1 on disks that
# are not the node's. `component=execution-node` is set only by the node's two
# disk blocks.
mapfile -t disks < <(gcloud compute disks list --project "$PROJECT" \
  --filter="labels.qip_journal=true AND labels.component=execution-node AND zone:${REGION}-" \
  --format='value(name,zone.basename())')
[ "${#disks[@]}" -ge 1 ] || fail "no disk labelled qip_journal=true and component=execution-node in ${REGION}; no node is deployed, so there is nothing to prove"

for row in "${disks[@]}"; do
  read -r name zone <<<"$row"
  json="$(gcloud compute disks describe "$name" --project "$PROJECT" --zone "$zone" --format=json)"
  type="$(echo "$json" | jq -r '.type // "" | split("/") | last')"
  [ "$type" = "hyperdisk-balanced" ] || fail "${name}: type is '${type}', not hyperdisk-balanced"
  echo "$json" | jq -e --arg env "$ENVIRONMENT" \
    '[.resourcePolicies // [] | .[] | split("/") | last | select(. == "qip-" + $env + "-journal-snapshots")] | length >= 1' >/dev/null \
    || fail "${name}: no journal snapshot schedule among resourcePolicies ($(echo "$json" | jq -c '.resourcePolicies // []'))"
  pass "${name}: hyperdisk-balanced with the journal snapshot schedule attached"
done
