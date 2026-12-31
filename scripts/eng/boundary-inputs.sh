#!/usr/bin/env bash
# What scripts/agent-guard.mjs judges a pull request by, read from GitHub:
#
#   scripts/eng/boundary-inputs.sh <number> <folder>
#
# Each approver's permission is asked for separately because only a writer's
# approval counts. A login whose permission cannot be read is left out, so its
# approval does not count either.
set -euo pipefail

pr="$1" out="$2"
case "${pr}" in '' | *[!0-9]*) echo "no pull request number" >&2; exit 1 ;; esac
mkdir -p "${out}"

for what in files commits reviews; do
  gh api --paginate --slurp "repos/${GITHUB_REPOSITORY}/pulls/${pr}/${what}?per_page=100" | jq 'flatten(1)' > "${out}/${what}.json"
done
jq -r '.[] | .filename, (.previous_filename // empty)' "${out}/files.json" | sort -u > "${out}/changed.txt"
[[ -s "${out}/changed.txt" ]] || { echo "GitHub lists no changed file for #${pr}" >&2; exit 1; }

echo '{}' > "${out}/permissions.json"
while IFS= read -r login; do
  [[ "${login}" =~ ^[A-Za-z0-9-]+$ ]] || continue
  permission="$(gh api "repos/${GITHUB_REPOSITORY}/collaborators/${login}/permission" --jq .permission 2> /dev/null || true)"
  jq --arg l "${login}" --arg p "${permission}" '.[$l] = $p' "${out}/permissions.json" > "${out}/permissions.next"
  mv "${out}/permissions.next" "${out}/permissions.json"
done < <(jq -r '[.[] | select(.state == "APPROVED") | .user.login // empty] | unique[]' "${out}/reviews.json")
