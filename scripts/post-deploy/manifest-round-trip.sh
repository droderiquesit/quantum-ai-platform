#!/usr/bin/env bash
# Post-deploy proof for the Source Manifest Registry (R12-DATA-8014): one
# manifest registered and read back by its canonical URI through the same
# adapter, variables and table the deployed deep brain uses, against the real
# Spanner database. The adapter is proven against an in-process double
# (qip-storage tests/manifest_registry.rs); only this shows the deployed
# instance, the table and an identity that may write it.
#
# Where it runs, and as whom. Spanner is reached through the TLS-terminating
# egress proxy (QIP_GCP_ENDPOINT, a plaintext address). The only committed
# hosts that serve one are the execution node and the ledger VM, each running
# the committed Envoy bootstrap whose `gcp` listener is 127.0.0.1:9101, and
# that is their loopback, so the proxy is reached through an SSH forward over
# IAP: run scripts/post-deploy/manifest-round-trip-via-node.sh, which opens the
# forward and calls this script with QIP_GCP_ENDPOINT set to its local end
# (http://127.0.0.1:19101 by default, forwarded to 127.0.0.1:9101 on the VM).
# Run directly, QIP_GCP_ENDPOINT must be an address that answers as that
# listener does; there is no other committed one. It runs with the `qip` binary
# from the release build, on the machine that holds `gcloud`. The
# identity is the deep brain's service account, impersonated for one access
# token (the person running it needs roles/iam.serviceAccountTokenCreator on
# that one account, granted for the check and removed after), so a pass shows
# what the deep brain itself can do, not what the person can. The token goes
# to the binary through QIP_GCP_ACCESS_TOKEN_FILE, a file under a private
# directory, never an argument or an environment value.
#
# It writes one row under the source `qip-post-deploy-probe`, keyed by the
# instant, so a re-run is a new original and never a revision of the last.
#
# What it proves, and what it does not. The probe row is not an ingested
# source: no connector arm runs on the committed configuration
# (`deepbrain_connector` stays null, decision 33.101). A pass shows the
# deployed instance, the table and the deep brain's own identity admit a
# write and a read by canonical URI through the adapter; it does not show a
# manifest the deep brain registered from an ingestion arm.
#
# Usage:
#   QIP_BIN=./qip PROJECT=<project> INSTANCE=qip-dev-global DATABASE=positions \
#   QIP_GCP_ENDPOINT=http://127.0.0.1:9101 \
#   DEEPBRAIN_SA=<deep brain service account email> \
#   scripts/post-deploy/manifest-round-trip.sh
#
# Exit status: 0 when the row read back is the row written, 1 otherwise.
set -euo pipefail

: "${QIP_BIN:?set QIP_BIN to the qip binary of the release build}"
: "${PROJECT:?set PROJECT to the project id}"
: "${INSTANCE:?set INSTANCE to the Spanner instance}"
: "${DATABASE:?set DATABASE to the Spanner database}"
TABLE="${TABLE:-source_manifest_kv}"
: "${QIP_GCP_ENDPOINT:?set QIP_GCP_ENDPOINT to the egress proxy address reachable from this network}"
: "${DEEPBRAIN_SA:?set DEEPBRAIN_SA to the deep brain service account email}"

fail() { echo "FAIL: $*" >&2; exit 1; }

dir="$(mktemp -d)"
chmod 0700 "$dir"
trap 'rm -rf "$dir"' EXIT
gcloud auth print-access-token --impersonate-service-account="$DEEPBRAIN_SA" > "$dir/token" \
  || fail "could not impersonate $DEEPBRAIN_SA for a token"
chmod 0600 "$dir/token"

out="$(QIP_MANIFEST_SPANNER_PROJECT="$PROJECT" QIP_MANIFEST_SPANNER_INSTANCE="$INSTANCE" \
  QIP_MANIFEST_SPANNER_DATABASE="$DATABASE" QIP_MANIFEST_SPANNER_TABLE="$TABLE" \
  QIP_GCP_ENDPOINT="$QIP_GCP_ENDPOINT" QIP_GCP_ACCESS_TOKEN_FILE="$dir/token" \
  "$QIP_BIN" source-manifest round-trip 2>&1)" || { echo "$out" >&2; fail "qip source-manifest round-trip exited non-zero"; }
case "$out" in
  ok:*) echo "$out" ;;
  *) echo "$out" >&2; fail "the round trip did not report ok" ;;
esac
