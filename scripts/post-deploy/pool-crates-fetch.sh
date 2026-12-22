#!/usr/bin/env bash
# Post-deploy check for the private build pool's egress (R12-CICD-10045,
# decision 33.469): read the first pool build's log for a crates index fetch
# through the allow rule. Read-only; changes nothing.
#
# The pool's workers have no public address once private egress is on, and
# reach crates.io's two hosts only through the egress rules the root writes
# with the same switch. Whether the pool's traffic even traverses the
# Engineering VPC, so that those rules govern it, is the one thing no file in
# this repository shows; a build that fetches the crates index is the evidence.
#
# Input, one of:
#   LOG_FILE=<path>                          a build log already saved
#   BUILD_ID=<id> PROJECT=<p> REGION=<r>     read it with `gcloud builds log`
# With neither, no pool build has been named: UNMEASURED, exit 0. Absent is not
# a pass, and a check nobody could run says nothing about the pool.
#
# Verdicts:
#   ok          the log shows the registry index being updated and crates being
#               downloaded or compiled, with no network error: exit 0.
#   FAIL        the log shows a network error (could not resolve, connection
#               refused or timed out, a failed fetch): exit 1 always, because a
#               build that needed the network and could not get it is the very
#               fault this check exists for.
#   UNMEASURED  the log shows neither a fetch nor an error (a fully cached build
#               needs no network and proves nothing): exit 0, or exit 1 under
#               REQUIRE=1, the setting for after a first uncached build.
#
# Usage:
#   LOG_FILE=build.log scripts/post-deploy/pool-crates-fetch.sh
#   REQUIRE=1 BUILD_ID=<id> PROJECT=<p> REGION=<r> scripts/post-deploy/pool-crates-fetch.sh
set -euo pipefail

REQUIRE="${REQUIRE:-0}"
LOG_FILE="${LOG_FILE:-}"
BUILD_ID="${BUILD_ID:-}"

unmeasured() {
  echo "UNMEASURED: $*"
  if [ "$REQUIRE" = "1" ]; then
    echo "FAIL: REQUIRE=1 and the pool's egress has not been measured" >&2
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

if grep -Eiq "could not resolve host|couldn't resolve host|failed to resolve|connection (refused|timed out|reset)|operation timed out|spurious network error|failed to (fetch|download|get)" "$LOG_FILE"; then
  echo "FAIL: the build log shows a network error:" >&2
  grep -Ei -m3 "could not resolve host|couldn't resolve host|failed to resolve|connection (refused|timed out|reset)|operation timed out|spurious network error|failed to (fetch|download|get)" "$LOG_FILE" >&2
  exit 1
fi

if grep -Eq "Updating (crates\.io|\`[^\`]*\`) index|Updating index" "$LOG_FILE" && grep -Eq "(Downloaded|Downloading|Compiling) " "$LOG_FILE"; then
  echo "ok: the pool build updated the crates index and fetched or compiled crates, with no network error"
  exit 0
fi

unmeasured "the log shows neither a crates index fetch nor a network error (a cached build needs none)"
