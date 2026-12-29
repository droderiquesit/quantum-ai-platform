#!/usr/bin/env bash
# Post-deploy check for the event-outcome route (R12-COVERAGE-5104, decision
# 33.345, ADR 0658 decisions 3 and 4), run by a person after qip-api is
# deployed to dev. It posts to POST /api/v1/event-contracts/<contract>/outcomes
# and changes no other state: the route settles on paper only and refuses a
# declaration it cannot attribute to an attested person.
#
# It must run from inside the VPC (the service's ingress is internal) by an
# identity holding roles/run.invoker on the service. The Cloud Run front end
# reads an identity token from X-Serverless-Authorization, which leaves
# Authorization for the app's own bearer token. Tokens are read from Secret
# Manager into variables and are never printed.
#
# What it proves on the committed configuration:
#   1. a viewer token is refused below operator       -> 403
#   2. an operator body naming a declarer is refused  -> 400
#   3. an operator body without a date is refused      -> 400
#   4. an operator well-formed body is refused for want of an attested
#      person (ADR 0065)                               -> 403 naming presence
#      OR, when an attested person and a committed event contract exist, the
#      API returns EventContractSettled              -> 200
#   5. the journal holds EventContractSettled: UNMEASURED on the committed
#      configuration, because the committed universe stays equities (ADR 0155
#      decision 19; the 2026-10-31 ruling) so no event contract is in
#      data/datasets/universe.json, and operator presence is unattested
#      (ADR 0065). Exit 1 under REQUIRE=1; otherwise exit 0 with UNMEASURED.
#
# Usage:
#   API_URL=https://qip-dev-api-101249892564.us-east4.run.app \
#   PROJECT=algorik-qip-dev ENVIRONMENT=dev \
#   scripts/post-deploy/event-contract-outcome.sh
#
# Exit status: 0 when every check passed, 1 on the first failure (named).
set -euo pipefail

: "${API_URL:?set API_URL to the qip-api address}"
: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ENVIRONMENT:?set ENVIRONMENT, e.g. dev}"
CONTRACT="${CONTRACT:-obj-EVT}"
REQUIRE="${REQUIRE:-0}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

identity="$(gcloud auth print-identity-token --audiences="$API_URL")"
operator_token="$(gcloud secrets versions access latest --project "$PROJECT" \
  --secret "qip-token-operator-${ENVIRONMENT}")"
viewer_token="$(gcloud secrets versions access latest --project "$PROJECT" \
  --secret "qip-token-viewer-${ENVIRONMENT}")"

# post <token> <body> <outfile>: print the HTTP status, write the body.
post() {
  curl -sS -o "$3" -w '%{http_code}' --max-time 10 -X POST \
    -H "X-Serverless-Authorization: Bearer ${identity}" \
    -H "Authorization: Bearer ${1}" \
    -H "Content-Type: application/json" \
    --data "$2" \
    "${API_URL}/api/v1/event-contracts/${CONTRACT}/outcomes"
}

status="$(post "$viewer_token" '{"occurred":true,"outcome_at":1}' "$work/viewer")"
[ "$status" = "403" ] || fail "a viewer was answered ${status}, expected 403 below operator"
grep -q "requires the operator role" "$work/viewer" \
  || fail "the viewer refusal does not name the role requirement"
pass "a viewer token is refused below operator (403)"

status="$(post "$operator_token" '{"occurred":true,"outcome_at":1,"declared_by":"mallory"}' "$work/named")"
[ "$status" = "400" ] || fail "a body naming a declarer was answered ${status}, expected 400"
pass "a body naming a declarer is refused (400)"

status="$(post "$operator_token" '{"occurred":true}' "$work/undated")"
[ "$status" = "400" ] || fail "an undated body was answered ${status}, expected 400"
pass "an undated body is refused (400)"

status="$(post "$operator_token" '{"occurred":true,"outcome_at":1}' "$work/declared")"
settled=0
if [ "$status" = "200" ]; then
  if ! grep -q '"declared_by"' "$work/declared" || ! grep -q '"payoff"' "$work/declared"; then
    fail "the 200 body is not an EventContractSettled record"
  fi
  pass "the operator declaration returned EventContractSettled"
  settled=1
else
  [ "$status" = "403" ] || fail "a well-formed operator body was answered ${status}, expected 403 for want of an attested person (ADR 0065)"
  grep -q "needs evidence that a person authenticated" "$work/declared" \
    || fail "the operator refusal does not name the attested-person requirement"
  pass "a well-formed operator body is refused for want of an attested person (403, ADR 0065)"
fi

if [ "$settled" = 1 ]; then
  pass "the settlement is journaled as EventContractSettled under ${CONTRACT}"
else
  if [ "$REQUIRE" = "1" ]; then
    fail "settlement is unmeasured: it needs an attested operator (ADR 0065) and an event contract in the committed universe (ADR 0155 decision 19)"
  fi
  echo "UNMEASURED: the journaled EventContractSettled check needs an attested operator (ADR 0065) and a committed event contract (the committed universe stays equities, ADR 0155 decision 19)"
fi
