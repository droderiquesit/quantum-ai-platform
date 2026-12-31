#!/usr/bin/env bash
# Refuse an event-schema change that the default branch's readers cannot read.
# The base lock comes from the commit this change forked from, so a change
# cannot pass by editing both sides of the comparison.
set -euo pipefail
cd "$(dirname "$0")/../.."
lock=backend/crates/libs/qip-events/schemas.lock.json
base="$(git merge-base HEAD refs/remotes/origin/main)" || {
  echo "schema-gate: no merge base with origin/main in this clone; fetch it with full history" >&2
  exit 1
}
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
git show "$base:$lock" > "$scratch/base.lock.json"
cd backend
cargo run --quiet --locked -p qip-cli --bin qip -- event-fabric schema-gate \
  --base "$scratch/base.lock.json" --head "${lock#backend/}"
