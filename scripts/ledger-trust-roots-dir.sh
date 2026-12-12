#!/usr/bin/env bash
# R12-CAPITAL-4086, decision 33.342: fill the one field the qip-api
# ledger-reads flip patch leaves open — the directory qip-api's copy of the
# CA Service pool's certificates is mounted under.
#
# The directory is named by the file's own bytes, as every configuration file
# is (ADR 0245, modules/cloudrun `config_prefixes`): the first sixteen hex
# characters of the SHA-256 of the file's lowercase hex SHA-256. Those bytes
# are the applied pool's certificates and exist only after SEC-10054's apply,
# so the field cannot be written ahead; and it must never be typed, because a
# typed hash is a mount at a path Terraform publishes nothing under. This
# derives it from the certificates themselves:
#
#   terraform -chdir=infrastructure/terraform output -raw ledger_trust_roots_pem \
#     > /tmp/ledger-trust-roots.pem
#   scripts/ledger-trust-roots-dir.sh /tmp/ledger-trust-roots.pem \
#     docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-ledger-reads-protected.patch \
#     > /tmp/ledger-reads.patch
#
# With one argument it prints the directory name and nothing else. With two,
# it prints the patch with every placeholder replaced, and refuses when the
# patch holds no placeholder (filled twice, or the wrong file) or when the
# certificates are empty or not PEM.
set -euo pipefail

readonly PLACEHOLDER='OWNER-FILLS-ledger-trust-roots-dir'

if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "usage: $0 <certificates.pem> [<patch>]" >&2
  exit 2
fi
roots="$1"
if [[ ! -s "$roots" ]]; then
  echo "refusing: $roots is missing or empty; the directory is named by the pool's applied certificates" >&2
  exit 1
fi
if ! grep -q -- '-----BEGIN CERTIFICATE-----' "$roots"; then
  echo "refusing: $roots holds no PEM certificate" >&2
  exit 1
fi

digest="$(sha256sum "$roots" | cut -d' ' -f1)"
directory="$(printf '%s' "$digest" | sha256sum | cut -c1-16)"

if [[ $# -eq 1 ]]; then
  printf '%s\n' "$directory"
  exit 0
fi
patch="$2"
if ! grep -q -- "$PLACEHOLDER" "$patch"; then
  echo "refusing: $patch holds no $PLACEHOLDER; it is filled already, or it is not the flip patch" >&2
  exit 1
fi
sed "s/$PLACEHOLDER/$directory/g" "$patch"
