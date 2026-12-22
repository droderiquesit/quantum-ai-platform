#!/usr/bin/env bash
# Post-deploy probe of the broker's retry and archive path (R12-FABRIC-8092, ADR
# 0764, decisions 33.494 and 33.499): one marked record sent to the broker's
# probe stream twice, which the broker must keep once, and the archive read to a
# bound. It runs ON THE NODE, over IAP SSH, as the node's own identity over the
# node's own link, because that is the path the claim is about. No operator
# identity is admitted by name (decision 33.494).
#
#   PROJECT=<id> ZONE=<zone> INSTANCE=<node vm> scripts/post-deploy/fabric-archive-probe.sh
#
# Preconditions, each a person's act and none done here: the broker's catalogue
# carries the probe stream (`probe_stream` true for one apply, the held flag
# patch), and the node image holds the `probe-archive` subcommand (the held apps
# patch, then a bake). Without either the probe is refused at producer init and
# says which.
#
# Exit status:
#   PROVEN       0: the retry was kept once and the archive covers the record.
#   UNMEASURED   0, or 1 under REQUIRE_PROBE=1: the bound passed with the archive
#                not yet covering the record, or the node is not reachable yet.
#   REFUSED      1: the broker appended the retry as a second record, or refused
#                the probe.
#   anything else  1: the node could not be asked, or answered nothing readable.
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id}"
: "${ZONE:?set ZONE to the zone of the node}"
: "${INSTANCE:?set INSTANCE to the VM name of the node}"
REQUIRE_PROBE="${REQUIRE_PROBE:-0}"

fail() { echo "FAIL: $*" >&2; exit 1; }

[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ && "$ZONE" =~ ^[a-z0-9-]+$ && "$INSTANCE" =~ ^[a-z0-9-]+$ ]] || fail "PROJECT, ZONE or INSTANCE is not a plain name"

# The same user, environment file and binary the node's own unit uses, so the
# probe sees the link and the token the node does.
remote="sudo systemd-run --quiet --pipe --wait --uid=qip-node -p EnvironmentFile=/etc/qip/execution-node/node.env /usr/local/bin/qip-edge-node probe-archive"

status=0
output="$(gcloud compute ssh "$INSTANCE" --project "$PROJECT" --zone "$ZONE" --tunnel-through-iap \
  --command "$remote" --quiet 2>&1)" || status=$?
printf '%s\n' "$output"
verdict="$(printf '%s\n' "$output" | grep -E '^(PROVEN|UNMEASURED|REFUSED):' | tail -1 || true)"

case "$verdict" in
  PROVEN:*) echo "ok: the broker kept the retry once and the archive covers the record"; exit 0 ;;
  REFUSED:*) fail "the broker's retry or archive path is wrong: ${verdict#REFUSED: }" ;;
  UNMEASURED:*)
    if [ "$REQUIRE_PROBE" = 1 ]; then fail "the probe is UNMEASURED and REQUIRE_PROBE=1: ${verdict#UNMEASURED: }"; fi
    echo "UNMEASURED: ${verdict#UNMEASURED: }"; exit 0 ;;
  *)
    if [ "$status" -ne 0 ]; then
      if [ "$REQUIRE_PROBE" = 1 ]; then fail "the node ${INSTANCE} could not be asked to probe (exit ${status})"; fi
      echo "UNMEASURED: the node ${INSTANCE} could not be asked to probe (exit ${status}); is the probe stream declared and the node image carrying probe-archive?"; exit 0
    fi
    fail "the node answered with no verdict" ;;
esac
