#!/usr/bin/env bash
# Creates the dedicated, ingest-only OpenObserve user the execution node pushes its
# metrics with, and stores its Authorization value in Secret Manager (R12-GCP-8036,
# decisions 33.481, reader r112). The root user is never used for ingest: it is read
# here only to create this one user, and its value never reaches an argument list, a
# log or this script's output.
#
# WHO, WHERE, UNDER WHICH IDENTITY. A person runs this once, from their own gcloud
# login, after the OpenObserve service exists. The two HTTP calls that touch the
# collector (create the user; ask to read as that user) run ON THE NODE over IAP SSH,
# as the node's own identity, with an identity token minted by the node's own
# metadata server: the service's ingress is internal and its one invoker is the
# node's account (the committed configuration), so a laptop cannot call it and the
# operator is NOT an invoker. The person's login needs only what it already has:
# Secret Manager read on the root user's two secrets and version-add on the ingest
# secret, and IAP SSH to the node. The root credentials and the new password travel
# to the node on the ssh session's standard input, never as arguments.
#
#   PROJECT=<id> ZONE=<zone> INSTANCE=<node vm> OPENOBSERVE_URL=https://<collector>.run.app \
#     scripts/post-deploy/openobserve-ingest-user.sh
#
# What it does, in order, and stops at the first refusal:
#   1. Refuses unless OPENOBSERVE_URL is an https run.app origin and the names are plain.
#   2. Does nothing, and says so, when the secret already has a version, unless
#      REGENERATE=1.
#   3. Reads the root user's email and password from Secret Manager, generates a random
#      password for ONE new user (INGEST_ROLE, default `user`), and sends both to the
#      node, which mints its identity token, creates the user and then asks, as that
#      user, for the organisation's stream list.
#   4. Requires a 401 or 403 on that read: a user that can read is refused, and NO
#      secret version is stored. Equally, no token, or a refused create, stores nothing.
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
: "${ZONE:?set ZONE to the zone of the node}"
: "${INSTANCE:?set INSTANCE to the VM name of the node}"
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
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ && "$ZONE" =~ ^[a-z0-9-]+$ && "$INSTANCE" =~ ^[a-z0-9-]+$ ]] || fail "PROJECT, ZONE or INSTANCE is not a plain name"
[[ "$ORG" =~ ^[A-Za-z0-9_-]+$ ]] || fail "ORG is not a plain organisation name"
[[ "$SECRET" =~ ^qip-openobserve-[a-z0-9-]+$ ]] || fail "SECRET is not a qip-openobserve-* secret"
[[ "$INGEST_USER" =~ ^[A-Za-z0-9._-]+@[A-Za-z0-9.-]+$ ]] || fail "INGEST_USER is not an email-shaped user id"
[[ "$INGEST_ROLE" =~ ^[a-z_]+$ ]] || fail "INGEST_ROLE is not a plain role name"

existing="$(gcloud secrets versions list "$SECRET" --project "$PROJECT" --limit 1 --format 'value(name)' 2>/dev/null || true)"
if [ -n "$existing" ] && [ "$REGENERATE" != "1" ]; then
  pass "${SECRET} already has a version; nothing was created (REGENERATE=1 makes a new user credential)"
  exit 0
fi

root_email="$(gcloud secrets versions access latest --secret "$ROOT_EMAIL_SECRET" --project "$PROJECT")" || fail "the root user's email cannot be read from ${ROOT_EMAIL_SECRET}"
root_password="$(gcloud secrets versions access latest --secret "$ROOT_PASSWORD_SECRET" --project "$PROJECT")" || fail "the root user's password cannot be read from ${ROOT_PASSWORD_SECRET}"

password="$(openssl rand -base64 33 | tr -d '\n=+/' | cut -c1-40)"
[ "${#password}" -ge 32 ] || fail "a random password could not be generated"

# The node's side: nothing but the two calls, reading its seven inputs from standard input.
# It prints three lines and nothing else: TOKEN=ok|none, CREATED=<code>, READ=<code>.
read -r -d '' remote <<'REMOTE' || true
read -r root_email; read -r root_password; read -r ingest_user; read -r ingest_password
read -r role; read -r org; read -r url
basic() { printf 'Basic %s' "$(printf '%s:%s' "$1" "$2" | base64 | tr -d '\n')"; }
token="$(curl -sf --max-time 10 -H 'Metadata-Flavor: Google' \
  "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/identity?audience=${url}" || true)"
if [ -z "$token" ]; then echo "TOKEN=none"; echo "CREATED=000"; echo "READ=000"; exit 0; fi
echo "TOKEN=ok"
api() {
  curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X "$1" \
    -H "X-Serverless-Authorization: Bearer ${token}" -H "Authorization: $3" \
    -H 'Content-Type: application/json' ${4:+-d "$4"} "${url}$2" || printf '000'
}
body="$(printf '{"email":"%s","password":"%s","role":"%s","first_name":"node","last_name":"ingest"}' "$ingest_user" "$ingest_password" "$role")"
created="$(api POST "/api/${org}/users" "$(basic "$root_email" "$root_password")" "$body")"
echo "CREATED=${created}"
case "$created" in 200|201) ;; *) echo "READ=000"; exit 0 ;; esac
echo "READ=$(api GET "/api/${org}/streams" "$(basic "$ingest_user" "$ingest_password")")"
REMOTE

# The remote script travels as the ssh command, base64 so that no quoting of it can go
# wrong, decoded and handed to `bash -c` ON the node; it holds no secret. Standard
# input carries only the seven data lines the script reads, root credentials and the
# new password among them, so nothing the node's shell is told to run is ever a
# credential, and a credential is never read as a command.
script_b64="$(printf '%s' "$remote" | base64 | tr -d '\n')"
answer="$(printf '%s\n' "$root_email" "$root_password" "$INGEST_USER" "$password" "$INGEST_ROLE" "$ORG" "$OPENOBSERVE_URL" \
  | gcloud compute ssh "$INSTANCE" --project "$PROJECT" --zone "$ZONE" --tunnel-through-iap \
  --command "bash -c \"\$(printf %s '${script_b64}' | base64 -d)\"" --quiet 2>/dev/null)" || fail "the node ${INSTANCE} could not be reached over IAP SSH; nothing was stored"

field() { printf '%s\n' "$answer" | sed -n "s/^$1=//p" | tail -1; }
token="$(field TOKEN)"
created="$(field CREATED)"
read_code="$(field READ)"

[ "$token" = "ok" ] || fail "the node could not mint an identity token for ${OPENOBSERVE_URL} from its metadata server; nothing was stored"
case "$created" in
  200|201) ;;
  *) fail "creating the ingest user answered ${created:-nothing}; nothing was stored" ;;
esac
case "$read_code" in
  401|403) pass "the ingest user is refused a read (${read_code}), so it is ingest-only" ;;
  *) fail "the ingest user was answered ${read_code:-nothing} when it asked to read the stream list; it is not ingest-only under role '${INGEST_ROLE}'. NO secret version was stored. Remove the user in OpenObserve and choose another INGEST_ROLE." ;;
esac

basic="Basic $(printf '%s:%s' "$INGEST_USER" "$password" | base64 | tr -d '\n')"
printf '%s' "$basic" | gcloud secrets versions add "$SECRET" --project "$PROJECT" --data-file=- >/dev/null \
  || fail "the credential could not be stored in ${SECRET}"
pass "stored a new version of ${SECRET} for ${INGEST_USER} (value not printed)"
