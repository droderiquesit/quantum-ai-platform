#!/usr/bin/env bash
# Post-deploy check for published reflex packages (R12-REASON-7203 item (c),
# ADR 0535). Read-only: it runs `qip reflex-package verify` for every published
# package under the reviewed path against the trust bundle the deployment
# holds. A person runs it after the artefact-signing KMS apply (decision
# 33.259) and after the two-person model-pack publish has signed a package and
# a person committed it. It writes nothing.
#
# The deep brain's start-up consumer refuses the process on any unsigned,
# altered, one-person or expired package at the same path (R12-REASON-7203
# item (a)); this check is the read-only opinion over that path a person can
# run before a deploy. An empty directory is UNMEASURED and exits 0: no
# package has been published yet, which is the state after every release act
# until a promotion is signed. REQUIRE=1 turns that into a failure, for after
# a package is expected.
#
# Usage:
#   PACKAGES_DIR=data/reflex-packages TRUST_BUNDLE=infrastructure/trust/dev.json \
#   QIP_BIN=./backend/target/release/qip scripts/post-deploy/reflex-packages.sh
#   REQUIRE=1 ... scripts/post-deploy/reflex-packages.sh
#
# Exit status: 0 when every package verifies (or none is published without
# REQUIRE=1), 1 on the first refusal, a missing bundle or directory, or
# REQUIRE=1 with no package published.
set -euo pipefail

PACKAGES_DIR="${PACKAGES_DIR:-data/reflex-packages}"
TRUST_BUNDLE="${TRUST_BUNDLE:-}"
QIP_BIN="${QIP_BIN:-qip}"
REQUIRE="${REQUIRE:-0}"

fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

[ -n "$TRUST_BUNDLE" ] || fail "set TRUST_BUNDLE to the trust bundle path the deployment holds"
[ -r "$TRUST_BUNDLE" ] || fail "TRUST_BUNDLE $TRUST_BUNDLE is not readable"
[ -d "$PACKAGES_DIR" ] || fail "PACKAGES_DIR $PACKAGES_DIR is not a directory"
if ! command -v "$QIP_BIN" >/dev/null 2>&1 && [ ! -x "$QIP_BIN" ]; then
  fail "QIP_BIN $QIP_BIN is not executable; build qip-cli or set QIP_BIN to it"
fi

shopt -s nullglob
files=("$PACKAGES_DIR"/*.json)
if [ "${#files[@]}" -eq 0 ]; then
  if [ "$REQUIRE" = "1" ]; then
    fail "no reflex package is published under $PACKAGES_DIR and REQUIRE=1"
  fi
  echo "UNMEASURED: no reflex package is published under $PACKAGES_DIR; nothing to verify"
  exit 0
fi

verified=0
for file in "${files[@]}"; do
  if ! out=$("$QIP_BIN" reflex-package verify "$file" --trust-bundle "$TRUST_BUNDLE" 2>&1); then
    fail "reflex package $file was refused against $TRUST_BUNDLE: $out"
  fi
  verified=$((verified + 1))
done
ok "$verified reflex package(s) under $PACKAGES_DIR verified against $TRUST_BUNDLE"
