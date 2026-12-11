#!/usr/bin/env bash
# R12-SEC-9109 post-apply real-key check (decision 33.259: "run the real-key
# check under kms"). Run by a person AFTER the release step has applied, in
# order, the bundle-date, kms-split and t5-04 patches, the dev artefact_signing
# apply, the committed infrastructure/trust/dev.json and the post-apply patch
# naming it, and after deploy.yml has rolled qip-api onto that configuration.
# Read-only gcloud calls; reports every failure and exits non-zero if any.
# Not run by a builder: it needs the deployed dev project.
#
# Why it does not sign a probe itself: each artefact key's signer binding is
# authoritative and names exactly one identity (the API's runtime account, or
# the model-pack publisher), so no person can call asymmetricSign on them, by
# design. The signing proof is qip-api's own start-up: with
# QIP_ARTEFACT_SIGNER=kms (catalogue.tf sets it once artefact_trust_bundle_file
# is named), qip-api signs a probe under each class through Cloud KMS and
# verifies it against the bundle the cells hold, and refuses to start on any
# mismatch (apps/qip-api/src/signing.rs, configure and prove_signer). So this
# script proves that start-up happened on the real keys, and separately that
# the bundle publishes exactly the public keys Cloud KMS holds.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
tfvars="$root/infrastructure/environments/dev/terraform.tfvars"
bundle="$root/infrastructure/trust/dev.json"
P="$(sed -n 's/^project_id[[:space:]]*=[[:space:]]*"\([a-z][a-z0-9-]*\)"[[:space:]]*$/\1/p' "$tfvars")"
R="$(sed -n 's/^region[[:space:]]*=[[:space:]]*"\([a-z0-9-]*\)"[[:space:]]*$/\1/p' "$tfvars")"
fail=0

[ -f "$bundle" ] || { echo "FAIL: $bundle is not committed; the release step has not rendered it"; exit 1; }
grep -q '^artefact_trust_bundle_file[[:space:]]*=[[:space:]]*"infrastructure/trust/dev.json"' "$tfvars" \
  || { echo "FAIL: dev does not name the bundle; apply wave1204-B79-R12-SEC-7014-trust-bundle-post-apply-protected.patch"; exit 1; }

# 1. Each class's key version in the bundle is an enabled HSM version, and
#    the bundle's public key (DER SubjectPublicKeyInfo, hex, as modules/spki-hex
#    renders it) is the one Cloud KMS returns for it.
while IFS=$'\t' read -r class version hex; do
  state=$(gcloud kms keys versions describe "$version" --format='value(state,protectionLevel)')
  [ "$state" = "ENABLED	HSM" ] || { echo "FAIL: $class $version is '$state', not ENABLED HSM"; fail=1; }
  kms_hex=$(gcloud kms keys versions get-public-key "$version" --output-file=- \
    | openssl pkey -pubin -outform DER 2>/dev/null | od -An -tx1 | tr -d ' \n')
  [ "$kms_hex" = "$(printf '%s' "$hex" | tr 'A-F' 'a-f')" ] \
    || { echo "FAIL: the bundle's $class public key is not the key Cloud KMS holds for $version"; fail=1; }
done < <(python3 -I -c '
import json, sys
for key in json.load(open(sys.argv[1]))["keys"]:
    print(key["class"], key["key_version"], key["public_key"], sep="\t")
' "$bundle")

# 2. qip-api started under KMS on the bundle's versions: its start-up banner
#    names each class's version, and no revision since reported the shared key.
api="qip-dev-api"
ready=$(gcloud run services describe "$api" --project "$P" --region "$R" \
  --format='value(status.conditions[0].type,status.conditions[0].status)')
[ "$ready" = "Ready	True" ] || { echo "FAIL: $api is '$ready', not Ready"; fail=1; }
banner=$(gcloud logging read \
  "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"$api\" AND textPayload:\"artefact signing:\"" \
  --project "$P" --freshness=1d --limit=1 --format='value(textPayload)')
case "$banner" in
  *"artefact signing: ECDSA P-256 per class (ADR 0110): policy "*) ;;
  *) echo "FAIL: $api's latest banner is not the KMS posture: '$banner'"; fail=1 ;;
esac
for class in policy halt envelope; do
  version=$(python3 -I -c '
import json, sys
print(next(k["key_version"] for k in json.load(open(sys.argv[1]))["keys"] if k["class"] == sys.argv[2]))
' "$bundle" "$class")
  case "$banner" in
    *"$class $version"*) ;;
    *) echo "FAIL: $api did not sign $class under the bundle's $version"; fail=1 ;;
  esac
done

# 3. Release manifests: the attestor verifies the HSM key, and deploy.yml
#    signs with it (R12-SEC-10053's patch).
keys=$(gcloud container binauthz attestors describe qip-dev-build --project "$P" \
  --format='value(userOwnedGrafeasNote.publicKeys[].id)')
case "$keys" in
  *"/cryptoKeys/qip-dev-attestor-hsm/cryptoKeyVersions/1"*) ;;
  *) echo "FAIL: the attestor does not hold the HSM key version: '$keys'"; fail=1 ;;
esac

[ "$fail" -eq 0 ] && echo "PASS: dev signs policy, halt and envelope under KMS HSM keys the committed bundle publishes"
exit "$fail"
