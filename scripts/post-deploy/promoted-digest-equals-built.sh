#!/usr/bin/env bash
# promoted-digest-equals-built.sh STAGES_JSON BUILT_DIGESTS
#
# Post-deploy check for R12-CICD-9112 ("the digest promoted to each stage
# equals the digest built once"), run by a person after Kargo has promoted a
# build. Read-only: it reads two files and changes nothing.
#
# STAGES_JSON is `kubectl get stages.kargo.akuity.io -n <project> -o json`,
# the list of Kargo Stages. For each Stage that has been promoted to, the
# freight deployed now is `.status.freightHistory[0]` (the CRD says the first
# item is the current one); every image in it is `.items[].images[]` with a
# `repoURL` and a `digest`.
#
# BUILT_DIGESTS has one `<image> <digest>` line per image deploy.yml built,
# the digest being what the images job pushed and signed:
#   gcloud artifacts docker images describe "$prefix/$binary:$sha" \
#     --format='value(image_summary.digest)'
# `<image>` is the repository's last path component (qip-api, qip-portal, ...).
#
# Exit status:
#   0  every image of every promoted Stage has exactly the built digest, and
#      at least one was compared
#   1  a digest differs, an image was promoted that was never built, or no
#      Stage had been promoted to (nothing was proven)
#   2  usage, an unreadable file, or a digest that is not sha256:<64 hex>
set -euo pipefail
export LC_ALL=C

if [ "$#" -ne 2 ]; then
  echo "usage: $0 STAGES_JSON BUILT_DIGESTS" >&2
  exit 2
fi
stages=$1
built=$2
for file in "$stages" "$built"; do
  [ -r "$file" ] || { echo "$file is not readable." >&2; exit 2; }
done
shape='^sha256:[0-9a-f]{64}$'

declare -A built_digest=()
while read -r image digest extra; do
  [ -n "$image" ] || continue
  if [ -z "$digest" ] || [ -n "$extra" ] || ! [[ "$digest" =~ $shape ]]; then
    echo "$built: '$image $digest $extra' is not '<image> sha256:<64 hex>'." >&2
    exit 2
  fi
  built_digest["$image"]=$digest
done <"$built"
if [ "${#built_digest[@]}" -eq 0 ]; then
  echo "$built names no built image; nothing to compare against." >&2
  exit 2
fi

rows="$(jq -r '
  .items[]? | .metadata.name as $stage
  | (.status.freightHistory[0].items // {}) | to_entries[]
  | .value.images[]? | [$stage, (.repoURL | split("/") | last), (.digest // "")] | @tsv
' "$stages")" || { echo "$stages is not a Stage list." >&2; exit 2; }

compared=0
failed=0
while IFS=$'\t' read -r stage image digest; do
  [ -n "$stage" ] || continue
  if [ -z "${built_digest[$image]:-}" ]; then
    echo "FAIL: stage $stage was promoted $image, which no build recorded." >&2
    failed=1
  elif [ "$digest" != "${built_digest[$image]}" ]; then
    echo "FAIL: stage $stage holds $image at ${digest:-<no digest>}, but the build produced ${built_digest[$image]}." >&2
    failed=1
  else
    echo "ok: stage $stage holds $image at the built digest."
  fi
  compared=$((compared + 1))
done <<<"$rows"

if [ "$compared" -eq 0 ]; then
  echo "FAIL: no Stage in $stages has been promoted to; nothing was proven." >&2
  exit 1
fi
[ "$failed" -eq 0 ] || exit 1
echo "every promoted image equals the digest built once (${compared} compared)."
