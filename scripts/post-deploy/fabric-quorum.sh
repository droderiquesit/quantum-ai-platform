#!/usr/bin/env bash
# Post-deploy check for the event fabric's regional quorum (R12-FABRIC-8076,
# decision 33.121): a quorum acknowledgement follows a Spanner commit, never
# precedes one. Run by a person after the release acts, in this order: the
# managed log's database, grant and broker egress (R12-FABRIC-7136 (a)-(c)),
# docs/blueprint/lanes/wave1204-B28-R12-FABRIC-8076-quorum-protected.patch,
# and infra.yml up on dev. Read-only: it reads each broker's /metrics over
# IAP SSH and counts rows in the managed log's Spanner table. It produces
# nothing; the traffic it watches is the deployment's own.
#
# Why it watches rather than produces: `qip event-fabric produce` is
# loopback-and-plaintext only, by design, and a deployed broker listens on
# mutual TLS. A check that needed its own producer would need a credential
# the person running it should not hold.
#
# The invariant, over one observation window on the serving leader:
#   * the leader's committed quorum acknowledgements grew (traffic flowed);
#   * every one of them is matched by a batch row committed to
#     `fabric_batches` in the same window (acks <= rows). An acknowledgement
#     with no row behind it is a record the cluster told a producer was
#     durable and that the lease's log does not hold.
#
# The producer. Nothing in the window is produced by this script; the only
# committed dev producer that feeds the quorum is `qip-edge-node` on the
# execution node (newyork-1), whose startup template sets QIP_FABRIC_URL to the
# brokers' name (execution-node/templates/startup.sh.tftpl) and which appends
# the cell's outcomes and ticks on every pass. No Cloud Run service sets a
# fabric URL today. So the check can pass only after the node patches are
# applied, `execution_nodes_enabled` is flipped and the node runs passes
# (QIP_VENUE_FEED=simulated). Before that the leader's committed count stays at
# zero: the check reports UNMEASURED and exits 0, as decision 33.467 rules and
# `ledger-slo.sh` already does. The release step runs it with REQUIRE_ACKS=1
# after the node-enable act, so a node that never produced fails the release
# check.
#
# Every metric and table name below is one qip-fabricd records or writes;
# qip-acceptance's post_deploy_scripts suite reads this file and fails if a
# name here is not one the binary uses.
#
# Usage:
#   PROJECT=algorik-qip-dev REGION=us-east4 \
#   SPANNER_INSTANCE=<ledger instance> SPANNER_DATABASE=<fabric log> \
#   BROKERS="us-east4-a:qip-dev-fabric-0 us-east4-b:qip-dev-fabric-1 us-east4-c:qip-dev-fabric-2" \
#   HEALTH_ADDR=127.0.0.1:9201 WINDOW_SECONDS=300 REQUIRE_ACKS=1 \
#   scripts/post-deploy/fabric-quorum.sh
#
# HEALTH_ADDR is QIP_EVENT_FABRIC_HEALTH_LISTEN as the broker's environment
# file sets it. Since lane B133 the broker's startup template writes it
# (127.0.0.1:<health_port>, module default 9201) and an Ops Agent Prometheus
# receiver scrapes the same port, so this check reads the series the
# deployment also collects. It has no default here: the check will not guess
# a port the binary was never told.
#
# Exit status: 0 when the invariant held, or when the leader acknowledged
# nothing and REQUIRE_ACKS is not 1 (reported UNMEASURED); 1 on the first
# failure (named).
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${REGION:?set REGION, the region the brokers lease under}"
: "${SPANNER_INSTANCE:?set SPANNER_INSTANCE to the instance of the managed log}"
: "${SPANNER_DATABASE:?set SPANNER_DATABASE to the database of the managed log}"
: "${BROKERS:?set BROKERS to zone:instance entries, space-separated}"
: "${HEALTH_ADDR:?set HEALTH_ADDR to QIP_EVENT_FABRIC_HEALTH_LISTEN of the brokers}"
WINDOW_SECONDS="${WINDOW_SECONDS:-300}"
REQUIRE_ACKS="${REQUIRE_ACKS:-0}"
[[ "$REQUIRE_ACKS" =~ ^[01]$ ]] || { echo "FAIL: REQUIRE_ACKS is 0 or 1" >&2; exit 1; }

SERVING_METRIC="qip_event_fabric_serving"
ACK_METRIC="qip_event_fabric_quorum_ack_ms_count"
BATCH_TABLE="fabric_batches"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

metrics_of() { # zone instance
  gcloud compute ssh "$2" --project "$PROJECT" --zone "$1" --tunnel-through-iap \
    --command "curl -sf --max-time 10 http://${HEALTH_ADDR}/metrics" --quiet
}

# The leader is the one broker whose serving gauge reads 1.
leader=""
for entry in $BROKERS; do
  IFS=: read -r zone instance <<<"$entry"
  body="$(metrics_of "$zone" "$instance")" || fail "$instance: /metrics did not answer"
  serving="$(printf '%s\n' "$body" | awk -v m="$SERVING_METRIC" 'index($1, m) == 1 && $NF == 1 {print "1"; exit}')"
  if [ "$serving" = "1" ]; then
    [ -z "$leader" ] || fail "two brokers report serving: $leader and $zone:$instance"
    leader="$zone:$instance"
  fi
done
[ -n "$leader" ] || fail "no broker reports $SERVING_METRIC 1; the quorum has no leader"
pass "leader is $leader"
IFS=: read -r leader_zone leader_instance <<<"$leader"

committed_acks() {
  metrics_of "$leader_zone" "$leader_instance" \
    | awk -v m="${ACK_METRIC}{" 'index($1, m) == 1 && $1 ~ /outcome="committed"/ {sum += $NF} END {printf "%d\n", sum}'
}

batch_rows() {
  gcloud spanner databases execute-sql "$SPANNER_DATABASE" --project "$PROJECT" \
    --instance "$SPANNER_INSTANCE" --format 'value(rows[0][0])' \
    --sql "SELECT COUNT(*) FROM ${BATCH_TABLE} WHERE region = '${REGION}'"
}

acks_before="$(committed_acks)"
rows_before="$(batch_rows)"
sleep "$WINDOW_SECONDS"
acks_after="$(committed_acks)"
rows_after="$(batch_rows)"

acks=$((acks_after - acks_before))
rows=$((rows_after - rows_before))
[ "$acks" -ge 0 ] || fail "the committed acknowledgement count fell from $acks_before to $acks_after; the counter reset or another broker answered"
[ "$rows" -ge 0 ] || fail "the ${BATCH_TABLE} row count fell from $rows_before to $rows_after; the table was truncated or another database answered"
if [ "$acks" -eq 0 ]; then
  if [ "$REQUIRE_ACKS" != "1" ]; then
    echo "UNMEASURED: the leader acknowledged nothing in ${WINDOW_SECONDS}s; no traffic was produced. The quorum invariant is not shown by this run; rerun with REQUIRE_ACKS=1 once a producer feeds the quorum."
    exit 0
  fi
  fail "the leader acknowledged nothing in ${WINDOW_SECONDS}s; no traffic, so nothing was shown"
fi
[ "$acks" -le "$rows" ] \
  || fail "$acks committed acknowledgements against $rows rows committed to $BATCH_TABLE: an acknowledgement preceded its commit"
pass "$acks committed acknowledgements, $rows batch rows committed: each acknowledgement followed a Spanner commit"
