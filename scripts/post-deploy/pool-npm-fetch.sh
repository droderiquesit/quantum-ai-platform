#!/usr/bin/env bash
# Post-deploy check for the private build pool's npm egress (R12-CICD-10045,
# decision 33.521): read the first pool build of the portal or the landing
# image for an `npm ci` that fetched its packages through the allow rule.
# Read-only; changes nothing.
#
# The portal's and landing's Dockerfiles run `npm ci`, and the lockfile resolves
# every package from registry.npmjs.org, which the pool's egress rules name
# beside crates.io's hosts. A worker with no public address that could not reach
# it would fail at `npm ci`; pool-crates-fetch.sh reads a binary's log and never
# sees this. Whether the pool's traffic traverses the Engineering VPC at all is
# the thing no file here shows, and a build that fetched its packages is the
# evidence.
#
# Input, one of:
#   LOG_FILE=<path>                          a build log already saved
#   BUILD_ID=<id> PROJECT=<p> REGION=<r>     read it with `gcloud builds log`
# With neither, no pool build has been named: UNMEASURED, exit 0. Absent is not
# a pass.
#
# Verdicts:
#   ok          the log shows npm adding packages (`added <n> packages`, n > 0)
#               and no network error: exit 0.
#   FAIL        the log shows a network error (npm ENOTFOUND, ETIMEDOUT,
#               ECONNREFUSED, ECONNRESET, EAI_AGAIN, a failed request, could not
#               resolve host) or an `apk` fetch failure ("network error",
#               "temporary error", "unable to select packages": the portal's
#               final stage runs `apk add` against dl-cdn.alpinelinux.org, which
#               the same egress set names, decision 33.523): exit 1 always.
#   UNMEASURED  the log shows neither (a layer-cached build needs no network and
#               proves nothing): exit 0, or exit 1 under REQUIRE=1, the setting
#               for after a first uncached build.
#
# Usage:
#   LOG_FILE=portal-build.log scripts/post-deploy/pool-npm-fetch.sh
#   REQUIRE=1 BUILD_ID=<id> PROJECT=<p> REGION=<r> scripts/post-deploy/pool-npm-fetch.sh
set -euo pipefail

REQUIRE="${REQUIRE:-0}"
LOG_FILE="${LOG_FILE:-}"
BUILD_ID="${BUILD_ID:-}"

unmeasured() {
  echo "UNMEASURED: $*"
  if [ "$REQUIRE" = "1" ]; then
    echo "FAIL: REQUIRE=1 and the pool's npm egress has not been measured" >&2
    exit 1
  fi
  exit 0
}

if [ -z "$LOG_FILE" ] && [ -z "$BUILD_ID" ]; then
  unmeasured "no pool build has been named (set LOG_FILE, or BUILD_ID with PROJECT and REGION); nothing was read"
fi

work=""
if [ -z "$LOG_FILE" ]; then
  : "${PROJECT:?set PROJECT with BUILD_ID}"
  : "${REGION:?set REGION with BUILD_ID}"
  [[ "$BUILD_ID" =~ ^[0-9a-f-]{8,64}$ ]] || { echo "FAIL: BUILD_ID is not a build id" >&2; exit 1; }
  [[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ ]] || { echo "FAIL: PROJECT is not a plain project id" >&2; exit 1; }
  [[ "$REGION" =~ ^[a-z][a-z0-9-]+$ ]] || { echo "FAIL: REGION is not a plain region" >&2; exit 1; }
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT
  LOG_FILE="${work}/build.log"
  gcloud builds log "$BUILD_ID" --project "$PROJECT" --region "$REGION" > "$LOG_FILE" \
    || { echo "FAIL: the log of build ${BUILD_ID} could not be read" >&2; exit 1; }
fi

[ -f "$LOG_FILE" ] || { echo "FAIL: ${LOG_FILE} is not a file" >&2; exit 1; }
[ -s "$LOG_FILE" ] || unmeasured "${LOG_FILE} is empty; the build wrote no log"

errors='npm (ERR!|error) (code )?(ENOTFOUND|ETIMEDOUT|ECONNREFUSED|ECONNRESET|EAI_AGAIN|ESOCKETTIMEDOUT|ENETUNREACH|EHOSTUNREACH)|network request to .* failed|request to https?://[^ ]+ failed|could not resolve host|couldn.t resolve host|getaddrinfo|connection (refused|timed out|reset)|operation timed out|(WARNING|ERROR): .*(temporary error|network error)|unable to select packages'
if grep -Eiq "$errors" "$LOG_FILE"; then
  echo "FAIL: the build log shows a network error:" >&2
  grep -Ei -m3 "$errors" "$LOG_FILE" >&2
  exit 1
fi

if grep -Eq "added [1-9][0-9]* packages?" "$LOG_FILE"; then
  echo "ok: the pool build's npm added packages, with no network error"
  exit 0
fi

unmeasured "the log shows neither npm adding packages nor a network error (a cached build needs none)"
