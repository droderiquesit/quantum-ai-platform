#!/usr/bin/env bash
# built-digests.sh PROJECT SHA
#
# Writes the BUILT_DIGESTS input of promoted-digest-equals-built.sh (R12
# CICD-9112): one `<image> <digest>` line per image the Kargo warehouse
# subscribes to, the digest being what the registry holds under the tag SHA
# (the commit deploy.yml built). Read-only: it asks the registry and writes to
# standard output. Run by a person after the first dev promotion:
#
#   scripts/post-deploy/built-digests.sh algorik-qip-dev "$SHA" > built.txt
#   kubectl get stages.kargo.akuity.io -n qip -o json > stages.json
#   scripts/post-deploy/promoted-digest-equals-built.sh stages.json built.txt
#
# The images are read from `infrastructure/gitops/kargo/base/warehouse.yaml`
# (override with WAREHOUSE), so the list cannot drift from what Kargo
# promotes: an image added to the warehouse is asked about here, and one
# missing from the registry stops the run.
#
# Exit status: 0 every warehouse image has a digest; 1 one has none; 2 usage.
set -euo pipefail
export LC_ALL=C

if [ "$#" -ne 2 ]; then
  echo "usage: $0 PROJECT SHA" >&2
  exit 2
fi
project=$1
sha=$2
if ! [[ "$project" =~ ^[a-z][a-z0-9-]{4,28}[a-z0-9]$ ]]; then
  echo "'$project' is not a project id." >&2
  exit 2
fi
if ! [[ "$sha" =~ ^[0-9a-f]{40}$ ]]; then
  echo "'$sha' is not a 40-digit commit." >&2
  exit 2
fi
warehouse="${WAREHOUSE:-$(dirname "$0")/../../infrastructure/gitops/kargo/base/warehouse.yaml}"
[ -r "$warehouse" ] || { echo "$warehouse is not readable." >&2; exit 2; }

repos="$(sed -n 's/^[[:space:]]*repoURL:[[:space:]]*//p' "$warehouse")"
[ -n "$repos" ] || { echo "$warehouse subscribes to no image." >&2; exit 2; }

failed=0
while IFS= read -r repo; do
  image="${repo##*/}"
  digest="$(gcloud artifacts docker images describe "${repo}:${sha}" \
    --project "$project" --format='value(image_summary.digest)' 2>/dev/null || true)"
  if ! [[ "$digest" =~ ^sha256:[0-9a-f]{64}$ ]]; then
    echo "FAIL: ${repo}:${sha} has no digest in the registry (got '${digest}')." >&2
    failed=1
    continue
  fi
  echo "${image} ${digest}"
done <<<"$repos"
exit "$failed"
