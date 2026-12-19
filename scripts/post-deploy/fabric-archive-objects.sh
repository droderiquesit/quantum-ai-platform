#!/usr/bin/env bash
# Post-deploy reader for the broker's archive (R12-FABRIC-8092, R12-FABRIC-1027,
# decisions 33.273, 33.467): once qip-fabricd has sealed a segment, the same
# content-addressed key must exist in the landing bucket AND in the
# retention-locked archive, because the broker writes the locked copy itself and
# reads it back before a segment counts as archived. An archive nobody reads back
# is an archive nobody knows exists.
#
# Read-only: it lists objects and never writes, copies or removes one. Run by a
# person after the dev tfvars patch that enables Cloud Storage and a broker that
# has run long enough to seal a segment:
#
#   LANDING_BUCKET=<segment bucket> ARCHIVE_BUCKET=<locked archive bucket> \
#     scripts/post-deploy/fabric-archive-objects.sh
#
# Either bucket empty is UNMEASURED and exits 0: a broker that has sealed nothing
# cannot be told from one that archives nowhere, and the answer is not a pass.
# REQUIRE_ARCHIVED=1 turns that into a failure, and also fails when objects exist
# on one side and no key is on both. The release step sets it only after the
# broker has run past its segment-seal interval (decision 33.467).
#
# NOT covered, and said so: the row asks for a retry of one batch that finds one
# archived object. A retry needs a client identity admitted by the broker (mutual
# TLS and the token), which this read-only reader does not hold; idempotence is
# held by qip-fabricd's own tests, not by this script.
#
# Exit status: 0 when a key is on both sides (or UNMEASURED without the switch),
# 1 on any failure, named.
set -euo pipefail

: "${LANDING_BUCKET:?set LANDING_BUCKET to the segment bucket}"
: "${ARCHIVE_BUCKET:?set ARCHIVE_BUCKET to the retention-locked archive bucket}"
PREFIX="${PREFIX:-}"
REQUIRE_ARCHIVED="${REQUIRE_ARCHIVED:-0}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

[[ "$LANDING_BUCKET" =~ ^[a-z0-9][a-z0-9._-]{1,61}[a-z0-9]$ ]] || fail "LANDING_BUCKET is not a bucket name"
[[ "$ARCHIVE_BUCKET" =~ ^[a-z0-9][a-z0-9._-]{1,61}[a-z0-9]$ ]] || fail "ARCHIVE_BUCKET is not a bucket name"
[ "$LANDING_BUCKET" != "$ARCHIVE_BUCKET" ] || fail "the landing bucket and the archive are one bucket; the landing copy expires and is never the only copy"
[[ "$PREFIX" =~ ^[A-Za-z0-9._/-]*$ ]] || fail "PREFIX is not an object-key prefix"

keys_of() { # bucket
  { gcloud storage ls "gs://$1/${PREFIX}**" 2>/dev/null || true; } | sed -n "s#^gs://$1/##p" | sort -u
}

landing="$(keys_of "$LANDING_BUCKET")"
archive="$(keys_of "$ARCHIVE_BUCKET")"
both="$(comm -12 <(printf '%s\n' "$landing") <(printf '%s\n' "$archive") | sed '/^$/d' | wc -l | tr -d ' ')"

if [ "$both" -gt 0 ]; then
  pass "${both} segment key(s) are in both the landing bucket and the locked archive"
elif [ -z "$landing" ] && [ -z "$archive" ]; then
  if [ "$REQUIRE_ARCHIVED" = "1" ]; then
    fail "neither bucket holds an object and REQUIRE_ARCHIVED=1 (decision 33.467)"
  fi
  echo "UNMEASURED: neither the landing bucket nor the locked archive holds an object yet. The broker may not have sealed a segment. Rerun with REQUIRE_ARCHIVED=1 once it has."
elif [ "$REQUIRE_ARCHIVED" = "1" ]; then
  fail "objects exist but no key is in both buckets (landing has $(printf '%s\n' "$landing" | sed '/^$/d' | wc -l | tr -d ' '), archive has $(printf '%s\n' "$archive" | sed '/^$/d' | wc -l | tr -d ' ')); the locked copy is written beside the landing one under the same key"
else
  echo "UNMEASURED: objects exist but no key is in both buckets yet. Rerun with REQUIRE_ARCHIVED=1 once the broker has sealed and archived a segment."
fi
