#!/usr/bin/env bash
# Generate one cell's mesh token and the hash line qip-api keeps for it
# (decision 33.343, R12-FABRIC-10077).
#
# Why a committed command: the keyed spine authenticates a lane by a per-cell
# bearer token, and qip-api holds only its SHA-256. The token's first version
# and the hash file are release acts done by a person; typed by hand, the hash
# is taken of a different byte string than the token written (a trailing
# newline is enough), and every poll from that node is then refused with
# nothing in the token or the hash to say why.
#
# What it does: writes a fresh token to <token-file> at mode 0600, refusing to
# overwrite one, and prints exactly one line, `<cell> <sha256>`, which is the
# line the hash file holds for that cell. The token is never printed, never
# echoed on an error, and never an argument. The hash is of the exact bytes
# in the file, with no trailing newline, which is how the node reads it back
# (`qip_core::secret` trims, and the generator does not write one to trim).
#
# Usage, from the repository root, once per cell:
#   scripts/mesh-token-generate.sh <cell> <token-file>  >> mesh-token-hashes
# then, for each cell, the person writes the token as the first version of
# `qip-mesh-token-<cell>-<environment>`:
#   gcloud secrets versions add qip-mesh-token-<cell>-<environment> \
#     --project <project> --data-file=<token-file>
# and shreds <token-file>. The accumulated `mesh-token-hashes` file, one line
# per served cell and exactly the served cells, is the first version of
# `qip-mesh-token-hashes-<environment>`.
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <cell> <token-file>" >&2
  exit 2
fi
cell="$1"
token_file="$2"

# The node-id grammar: lower-case letters, digits and hyphens, not leading or
# trailing with a hyphen. Anything else is refused rather than corrected, as
# qip-api refuses a served cell that does not match it.
case "$cell" in
  ''|*[!a-z0-9-]*|-*|*-)
    echo "refusing: '$cell' is not a cell name (lower-case letters, digits and hyphens, no leading or trailing hyphen)" >&2
    exit 2
    ;;
esac
if [ "${#cell}" -gt 63 ]; then
  echo "refusing: the cell name is longer than 63 characters" >&2
  exit 2
fi
if [ -e "$token_file" ]; then
  echo "refusing: $token_file already exists; a token is written once and never overwritten" >&2
  exit 2
fi

# 32 random bytes as 64 hex characters, from the system's generator.
token="$(openssl rand -hex 32)"
case "$token" in
  *[!0-9a-f]*|'') echo "refusing: the generator returned something that is not hex" >&2; exit 1 ;;
esac
if [ "${#token}" -ne 64 ]; then
  echo "refusing: the generator returned ${#token} characters, not 64" >&2
  exit 1
fi

umask 077
printf '%s' "$token" > "$token_file"
chmod 0600 "$token_file"

hash="$(printf '%s' "$token" | sha256sum | cut -d' ' -f1)"
unset token
printf '%s %s\n' "$cell" "$hash"
