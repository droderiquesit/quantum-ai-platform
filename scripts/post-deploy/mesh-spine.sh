#!/usr/bin/env bash
# Post-deploy check for the keyed mesh spine (R12-FABRIC-10077, decision
# 33.343): the release proof the decision names, as a read-only script.
#
# Run by a person after the release acts, in the order docs/blueprint/lanes/
# wave1210-release-step.md lists under 33.343: the three ORCH apps patches,
# wave1204-B130-R12-FABRIC-10077-keyed-spine-release-protected.patch, the
# first versions of the token secrets and of the hash file
# (scripts/mesh-token-generate.sh), and infra.yml up on dev with
# execution_nodes_enabled true.
#
# Read-only: it GETs a lane's /health, reads a node's /metrics and the API
# service's scaling, and never POSTs, polls or publishes (a poll acknowledges
# a grant, and a check must not move what it checks). It never prints a token:
# the mesh token is read from the node's tmpfs file into a variable the script
# unsets, and an ID token is requested from the node's own metadata server.
#
# Two parts, because the proof spans two machines.
#
# `node`: on the execution node (gcloud compute ssh --tunnel-through-iap),
# where the metadata server, the tmpfs token and the pinned roots are.
#   CENTRE_URL=https://qip-dev-api-<project number>.us-east4.run.app \
#   CELL=newyork-1 [OTHER_CELL=<another served cell>] \
#   scripts/post-deploy/mesh-spine.sh node
# Proves, in order:
#   1. 200 with the node's ID token and its own cell's mesh token;
#   2. 403 with no ID token (Cloud Run's invoker check, before qip-api);
#   3. a wrong mesh token is refused (401 or 403), never 200;
#   4. another served cell's path refuses this cell's token (403), when
#      OTHER_CELL names one; dev serves one cell, so it is reported SKIPPED
#      and not claimed;
#   5. the run.app chain verifies against the pinned Google roots.
#
# `project`: from a machine with gcloud, read-only.
#   PROJECT=algorik-qip-dev REGION=us-east4 ENVIRONMENT=dev \
#   scripts/post-deploy/mesh-spine.sh project
# Proves the API is configured as exactly one instance while it serves the
# spine: min = max = 1.
#
# `watch`: on the node, while a person issues one `POST /cycle` and the script
# times the cell applied policy sequence moving.
#   CYCLE_SECONDS=<the cycle period> METRICS_URL=http://127.0.0.1:<health port>/metrics \
#   scripts/post-deploy/mesh-spine.sh watch
# Passes when the policy sequence advances within CYCLE_SECONDS + 1 of the
# moment it prints TRIGGER NOW. It does not engage a halt: that is mutating,
# and the halt's confirmation is exercised by the custody-halt drill, not here.
#
# Every metric name below is one qip-edge records; qip-acceptance's
# mesh_spine_scripts suite reads telemetry.rs and fails if one is not.
set -euo pipefail

mode="${1:-}"
fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "PASS: $*"; }

http_status() {
  # Prints only the status code; the body of a refusal is not needed, and a
  # body must never be able to carry a token back into the output.
  curl -sS -o /dev/null -w '%{http_code}' --max-time 10 "$@"
}

case "$mode" in
  node)
    : "${CENTRE_URL:?CENTRE_URL is the run.app URL of the centre}"
    : "${CELL:?CELL is the cell of this node}"
    token_file="${MESH_TOKEN_FILE:-/run/qip/secrets/mesh-token}"
    roots="${GOOGLE_ROOTS:-/etc/qip/trust/google-roots.pem}"
    [ -r "$token_file" ] || fail "no readable mesh token at $token_file; the node's startup fetches it only with a centre named"
    [ -r "$roots" ] || fail "no pinned Google roots at $roots"
    host="${CENTRE_URL#https://}"
    mesh_token="$(cat "$token_file")"
    id_token="$(curl -fsS --max-time 10 -H 'Metadata-Flavor: Google' \
      "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/identity?audience=${CENTRE_URL}")" \
      || fail "the metadata server gave no ID token for ${CENTRE_URL}"
    lane="${CENTRE_URL}/v1/mesh/cells/${CELL}/health"

    status="$(http_status --cacert "$roots" -H "x-serverless-authorization: Bearer ${id_token}" \
      -H "Authorization: Bearer ${mesh_token}" "$lane")"
    [ "$status" = "200" ] || fail "1: ${CELL}'s lane answered ${status} with an ID token and its own mesh token, expected 200"
    pass "1: 200 with the ID token and ${CELL}'s own mesh token"

    status="$(http_status --cacert "$roots" -H "Authorization: Bearer ${mesh_token}" "$lane")"
    [ "$status" = "403" ] || fail "2: ${CELL}'s lane answered ${status} with no ID token, expected 403 from Cloud Run's invoker check"
    pass "2: 403 without an ID token"

    wrong="$(printf '%s' "$mesh_token" | tr '0-9a-f' 'a-f0-9')"
    [ "$wrong" != "$mesh_token" ] || fail "3: could not derive a wrong token"
    status="$(http_status --cacert "$roots" -H "x-serverless-authorization: Bearer ${id_token}" \
      -H "Authorization: Bearer ${wrong}" "$lane")"
    case "$status" in
      401|403) pass "3: a wrong mesh token is refused (${status})" ;;
      *) fail "3: a wrong mesh token was answered ${status}, expected 401 or 403" ;;
    esac

    if [ -n "${OTHER_CELL:-}" ]; then
      status="$(http_status --cacert "$roots" -H "x-serverless-authorization: Bearer ${id_token}" \
        -H "Authorization: Bearer ${mesh_token}" "${CENTRE_URL}/v1/mesh/cells/${OTHER_CELL}/health")"
      [ "$status" = "403" ] || fail "4: ${OTHER_CELL}'s lane answered ${status} to ${CELL}'s token, expected 403"
      pass "4: ${CELL}'s token is refused on ${OTHER_CELL}'s lane (403)"
    else
      echo "SKIPPED: 4: no OTHER_CELL given; another cell's token was not exercised, and is not claimed"
    fi

    verify="$(echo | openssl s_client -connect "${host}:443" -servername "${host}" \
      -CAfile "$roots" -verify_return_error 2>&1 || true)"
    case "$verify" in
      *"Verification: OK"*|*"Verify return code: 0 (ok)"*) pass "5: the run.app chain verifies against ${roots}" ;;
      *) fail "5: the run.app chain did not verify against ${roots}" ;;
    esac
    unset mesh_token id_token wrong
    ;;

  project)
    : "${PROJECT:?PROJECT is the cloud project}"
    : "${REGION:?REGION is the Cloud Run region}"
    : "${ENVIRONMENT:?ENVIRONMENT is dev, test or stage}"
    case "$ENVIRONMENT" in dev|test|stage) ;; *) fail "ENVIRONMENT is dev, test or stage; prod is never checked from here" ;; esac
    scale="$(gcloud run services describe "qip-${ENVIRONMENT}-api" --project "$PROJECT" --region "$REGION" \
      --format='value(spec.template.metadata.annotations["autoscaling.knative.dev/minScale"],spec.template.metadata.annotations["autoscaling.knative.dev/maxScale"])')"
    [ "$scale" = "$(printf '1\t1')" ] || fail "qip-${ENVIRONMENT}-api scaling is '${scale}', expected min 1 and max 1 while it serves the spine"
    pass "qip-${ENVIRONMENT}-api is min 1, max 1"
    ;;

  watch)
    : "${CYCLE_SECONDS:?CYCLE_SECONDS is the cycle period in whole seconds}"
    : "${METRICS_URL:?METRICS_URL is the metrics URL of the node}"
    value() { curl -fsS --max-time 5 "$METRICS_URL" | awk -v name="$1" '$1 ~ "^" name "($|\\{)" { print $2; exit }'; }
    before="$(value qip_edge_policy_sequence)"
    [ -n "$before" ] || fail "the node's /metrics carries no qip_edge_policy_sequence"
    echo "TRIGGER NOW: issue one POST /cycle; watching for $((CYCLE_SECONDS + 1))s"
    start="$(date +%s.%N)"
    deadline=$(( $(date +%s) + CYCLE_SECONDS + 1 ))
    while [ "$(date +%s)" -le "$deadline" ]; do
      now="$(value qip_edge_policy_sequence)"
      if [ -n "$now" ] && [ "$now" != "$before" ]; then
        elapsed="$(awk -v a="$start" -v b="$(date +%s.%N)" 'BEGIN { printf "%.2f", b - a }')"
        pass "policy sequence ${before} -> ${now} in ${elapsed}s (limit $((CYCLE_SECONDS + 1))s)"
        exit 0
      fi
      sleep 0.2
    done
    fail "the cell's applied policy sequence stayed at ${before} for $((CYCLE_SECONDS + 1))s after the trigger"
    ;;

  *)
    echo "usage: $0 node|project|watch (see the header)" >&2
    exit 2
    ;;
esac
