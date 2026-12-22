#!/usr/bin/env bash
# Post-deploy check for the canary revert (R12-CICD-9115, decision 33.486, ADR
# 0763): after a promotion run with the dev fault-injection drill
# (infrastructure/gitops/envs/dev/drills/refuse-canary.yaml), read the default
# branch's checkout for what the revert must have left. Read-only.
#
# Usage, from a checkout of the default branch after the drill promotion:
#   ENVIRONMENT=dev PROMOTION=<the promotion's name> scripts/post-deploy/canary-revert-drill.sh
#   REQUIRE=1 ENVIRONMENT=dev PROMOTION=<name> scripts/post-deploy/canary-revert-drill.sh
#
# ok          the incident record incidents/<env>-<promotion>.yaml exists with
#             `state: open`, and envs/<env>/api.yaml routes all traffic to the
#             stable target (index 0 at 100, index 1 at 0): exit 0.
# FAIL        the record exists but the traffic is not back on stable, or the
#             record is not open: exit 1. A revert that left traffic on a
#             canary is the fault this check exists for.
# UNMEASURED  no PROMOTION named, or no record for it: the drill has not been
#             run (or the promotion did not reach the revert), so nothing was
#             measured: exit 0, or exit 1 under REQUIRE=1, the setting for
#             after a drill promotion has finished.
set -euo pipefail

ENVIRONMENT="${ENVIRONMENT:-dev}"
PROMOTION="${PROMOTION:-}"
REQUIRE="${REQUIRE:-0}"
[[ "$ENVIRONMENT" =~ ^[a-z][a-z0-9-]*$ ]] || { echo "FAIL: ENVIRONMENT is not a plain name" >&2; exit 1; }

unmeasured() {
  echo "UNMEASURED: $*"
  if [ "$REQUIRE" = "1" ]; then
    echo "FAIL: REQUIRE=1 and the revert has not been measured" >&2
    exit 1
  fi
  exit 0
}

[ -n "$PROMOTION" ] || unmeasured "no promotion is named (set PROMOTION); the drill has not been read"
[[ "$PROMOTION" =~ ^[A-Za-z0-9._-]+$ ]] || { echo "FAIL: PROMOTION is not a plain name" >&2; exit 1; }

record="infrastructure/gitops/incidents/${ENVIRONMENT}-${PROMOTION}.yaml"
manifest="infrastructure/gitops/envs/${ENVIRONMENT}/api.yaml"
[ -f "$record" ] || unmeasured "${record} does not exist; the promotion did not reach its revert, or the drill was not run"
[ -f "$manifest" ] || { echo "FAIL: ${manifest} is missing" >&2; exit 1; }

grep -qE '^state: open[[:space:]]*$' "$record" || { echo "FAIL: ${record} is not state: open" >&2; exit 1; }

# The two traffic targets' percentages, in order.
mapfile -t percents < <(awk '/^  traffic:/{t=1;next} t&&/^  [A-Za-z]/{t=0} t&&/percent:/{print $NF}' "$manifest" | head -2)
[ "${#percents[@]}" -ge 2 ] || { echo "FAIL: ${manifest} does not name two traffic percentages" >&2; exit 1; }
if [ "${percents[0]}" = "100" ] && [ "${percents[1]}" = "0" ]; then
  echo "ok: ${record} is open and ${manifest} routes 100% to the stable target with the canary at 0%"
  exit 0
fi
echo "FAIL: ${manifest} has traffic ${percents[0]}/${percents[1]}, not 100/0; the revert left a share on the canary" >&2
exit 1
