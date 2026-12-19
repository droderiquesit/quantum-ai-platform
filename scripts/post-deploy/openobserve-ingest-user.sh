#!/usr/bin/env bash
# Creates the dedicated, ingest-only OpenObserve user the execution node pushes its
# metrics with, and stores its Authorization value in Secret Manager (R12-GCP-8036,
# decision 33.481). The root user is never used for ingest: it is read here only to
# create this one user, and its value never leaves this process.
#
# Run by a person, once, after the OpenObserve service exists and the owner has named
# the operator an invoker of it (the service's ingress is internal and its only other
# invoker is the node's own account). The node reads the stored value into tmpfs at
# boot and names it to the push as a file.
#
#   PROJECT=<id> OPENOBSERVE_URL=https://<collector>.run.app \
#     scripts/post-deploy/openobserve-ingest-user.sh
#
# What it does, in order, and stops at the first refusal:
#   1. Refuses unless OPENOBSERVE_URL is an https run.app origin.
#   2. Does nothing, and says so, when the secret already has a version, unless
#      REGENERATE=1.
#   3. Reads the root user's email and password from Secret Manager, mints the
#      operator's identity token for the service, and creates ONE user with a random
#      password (INGEST_ROLE, default `user`).
#   4. Proves the new user is ingest-only the way that is observable without writing
#      anything: it asks for the organisation's stream list as that user and requires
#      a 401 or 403. A user that can read is refused, and NO secret version is stored.
#   5. Stores `Basic <base64(email:password)>` as a new version of the secret. The
#      value is passed on stdin and is printed nowhere.
#
# Not verified here, and said so: that OpenObserve's `user` role is the one that
# ingests and cannot read in the version deployed. Step 4 is what checks it; a
# different role name is INGEST_ROLE's to change.
#
# Exit status: 0 on a stored version or an already provisioned secret, 1 on a
# refusal (named).
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id}"
: "${OPENOBSERVE_URL:?set OPENOBSERVE_URL to the https run.app address of the collector}"
ORG="${ORG:-default}"
SECRET="${SECRET:-qip-openobserve-node-ingest}"
INGEST_USER="${INGEST_USER:-node-ingest@qip.invalid}"
INGEST_ROLE="${INGEST_ROLE:-user}"
ROOT_EMAIL_SECRET="${ROOT_EMAIL_SECRET:-qip-openobserve-root-email}"
ROOT_PASSWORD_SECRET="${ROOT_PASSWORD_SECRET:-qip-openobserve-root-password}"
REGENERATE="${REGENERATE:-0}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

[[ "$OPENOBSERVE_URL" =~ ^https://[a-z0-9][a-z0-9.-]*\.run\.app$ ]] || fail "OPENOBSERVE_URL is not an https run.app origin"
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ ]] || fail "PROJECT is not a plain project id"
[[ "$ORG" =~ ^[A-Za-z0-9_-]+$ ]] || fail "ORG is not a plain organisation name"
[[ "$SECRET" =~ ^qip-openobserve-[a-z0-9-]+$ ]] || fail "SECRET is not a qip-openobserve-* secret"
[[ "$INGEST_USER" =~ ^[A-Za-z0-9._-]+@[A-Za-z0-9.-]+$ ]] || fail "INGEST_USER is not an email-shaped user id"
[[ "$INGEST_ROLE" =~ ^[a-z_]+$ ]] || fail "INGEST_ROLE is not a plain role name"

existing="$(gcloud secrets versions list "$SECRET" --project "$PROJECT" --limit 1 --format 'value(name)' 2>/dev/null || true)"
if [ -n "$existing" ] && [ "$REGENERATE" != "1" ]; then
  pass "${SECRET} already has a version; nothing was created (REGENERATE=1 makes a new user credential)"
  exit 0
fi

idtoken="$(gcloud auth print-identity-token --audiences="$OPENOBSERVE_URL")" || fail "no identity token for ${OPENOBSERVE_URL}; the operator must be an invoker of the service"
root_email="$(gcloud secrets versions access latest --secret "$ROOT_EMAIL_SECRET" --project "$PROJECT")" || fail "the root user's email cannot be read from ${ROOT_EMAIL_SECRET}"
root_password="$(gcloud secrets versions access latest --secret "$ROOT_PASSWORD_SECRET" --project "$PROJECT")" || fail "the root user's password cannot be read from ${ROOT_PASSWORD_SECRET}"

password="$(openssl rand -base64 33 | tr -d '\n=+/' | cut -c1-40)"
[ "${#password}" -ge 32 ] || fail "a random password could not be generated"

basic() { printf 'Basic %s' "$(printf '%s:%s' "$1" "$2" | base64 | tr -d '\n')"; }
api() { # method path authorization [body]
  local code
  code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X "$1" \
    -H "X-Serverless-Authorization: Bearer ${idtoken}" -H "Authorization: $3" \
    -H 'Content-Type: application/json' ${4:+-d "$4"} "${OPENOBSERVE_URL}$2")" || code=000
  printf '%s' "$code"
}

body="$(printf '{"email":"%s","password":"%s","role":"%s","first_name":"node","last_name":"ingest"}' "$INGEST_USER" "$password" "$INGEST_ROLE")"
created="$(api POST "/api/${ORG}/users" "$(basic "$root_email" "$root_password")" "$body")"
case "$created" in
  200|201) ;;
  *) fail "creating the ingest user answered ${created}; nothing was stored" ;;
esac

ingest_auth="$(basic "$INGEST_USER" "$password")"
read_code="$(api GET "/api/${ORG}/streams" "$ingest_auth")"
case "$read_code" in
  401|403) pass "the ingest user is refused a read (${read_code}), so it is ingest-only" ;;
  *) fail "the ingest user was answered ${read_code} when it asked to read the stream list; it is not ingest-only under role '${INGEST_ROLE}'. NO secret version was stored. Remove the user in OpenObserve and choose another INGEST_ROLE." ;;
esac

printf '%s' "$ingest_auth" | gcloud secrets versions add "$SECRET" --project "$PROJECT" --data-file=- >/dev/null \
  || fail "the credential could not be stored in ${SECRET}"
pass "stored a new version of ${SECRET} for ${INGEST_USER} (value not printed)"
