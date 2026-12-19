#!/usr/bin/env bash
# Post-deploy check for the release-standing route (R12-OBS-9156, ADR 0504),
# run by a person after qip-api is deployed to dev. Read-only: it sends GET
# requests to /api/v1/release/<plane> and changes nothing.
#
# It must run from inside the VPC (the service's ingress is internal) by an
# identity holding roles/run.invoker on the service. The Cloud Run front end
# reads an identity token from X-Serverless-Authorization, which leaves
# Authorization for the app's own Monitor bearer token, the token the Kargo
# step presents. The token is read from Secret Manager into a variable and is
# never printed.
#
# What it proves, each a refusal or an answer a promotion step reads:
#   1. no bearer token        -> 401 (the route checks the token)
#   2. kernel                 -> 200 (a plane the freight carries proceeds)
#   3. portfolio              -> 200
#   4. an undeclared plane    -> 404 (a typo cannot become an always-pass)
#   5. SPENT_PLANE, if given  -> 409 (a spent budget refuses that plane)
# A spent budget cannot be manufactured on a deployment without feeding it
# real breaks, so check 5 runs only when the caller names a plane known to be
# spent; the same 409 is proved against a driven platform by qip-api's
# release_routes tests.
#
# Usage:
#   API_URL=https://qip-dev-api-101249892564.us-east4.run.app \
#   PROJECT=algorik-qip-dev ENVIRONMENT=dev scripts/post-deploy/release-standing.sh
#
# Exit status: 0 when every check passed, 1 on the first failure (named).
set -euo pipefail

: "${API_URL:?set API_URL to the qip-api address, as releaseStandingURL names it}"
: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ENVIRONMENT:?set ENVIRONMENT, e.g. dev}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

identity="$(gcloud auth print-identity-token --audiences="$API_URL")"
token="$(gcloud secrets versions access latest --project "$PROJECT" \
  --secret "qip-token-monitor-${ENVIRONMENT}")"

status() { # plane [with_token]
  local args=(-s -o /dev/null -w '%{http_code}' --max-time 10
    -H "X-Serverless-Authorization: Bearer ${identity}")
  if [ "${2:-yes}" = yes ]; then args+=(-H "Authorization: Bearer ${token}"); fi
  curl "${args[@]}" "${API_URL}/api/v1/release/$1"
}

[ "$(status kernel no)" = 401 ] || fail "a request with no bearer token was not refused with 401"
pass "no bearer token is refused (401)"
for plane in kernel portfolio; do
  [ "$(status "$plane")" = 200 ] || fail "${plane}: expected 200 for a plane the freight carries"
  pass "${plane} answers 200"
done
[ "$(status no-such-plane)" = 404 ] || fail "an undeclared plane did not answer 404"
pass "an undeclared plane answers 404"
if [ -n "${SPENT_PLANE:-}" ]; then
  [ "$(status "$SPENT_PLANE")" = 409 ] || fail "${SPENT_PLANE}: expected 409 for a plane whose budget is spent"
  pass "${SPENT_PLANE} answers 409 (budget spent)"
fi
