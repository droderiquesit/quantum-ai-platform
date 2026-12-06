#!/bin/bash

set -euo pipefail

# CICD-102: desired state names bytes, never a tag. Every `images:` entry of
# every kustomization the GitOps tree ships must carry a `digest:` of the form
# sha256:<64 hex> (or the TO-PIN placeholder for an unbuilt image) and must not
# carry a `newTag:` — a tag is mutable, and Binary Authorization looks for an
# attestation of the digest a revision asks for, so a tag-only reference is
# either unattested or attested for different bytes than were tested.
# The attestation itself is required by the policy in
# infrastructure/terraform/modules/binaryauthorization (REQUIRE_ATTESTATION).
#
# An earlier version only matched lines that already looked like a good
# digest, so an entry with a tag and no digest, or a quoted digest, was never
# seen and passed. This one reads entry by entry and refuses what is absent.
#
# Run from the repository root (CI does); the tests run it from a fixture root.

failed=0
shopt -s nullglob
files=(infrastructure/gitops/envs/*/kustomization.yaml
       infrastructure/gitops/bootstrap/*/overlays/*/kustomization.yaml)

for f in "${files[@]}"; do
  out=$(awk -v file="$f" '
    function finish() {
      if (inentry) {
        if (tag != "") { printf "✗ %s: image %s names a tag (newTag: %s); a tag is mutable, pin a digest\n", file, name, tag; bad=1 }
        if (digest == "") { printf "✗ %s: image %s has no digest; a tag-only reference is refused\n", file, name; bad=1 }
        else if (digest == "TO-PIN") { printf "✓ %s: %s TO-PIN marker allowed (unbuilt image)\n", file, name }
        else if (digest !~ /^sha256:[a-f0-9]{64}$/) { printf "✗ %s: image %s has invalid digest %s\n", file, name, digest; bad=1 }
        else { printf "✓ %s: %s digest has valid format\n", file, name }
      }
      inentry=0; name=""; tag=""; digest=""
    }
    function val(s) { sub(/^[^:]*:[ \t]*/, "", s); sub(/[ \t]+#.*$/, "", s); gsub(/["\047]/, "", s); sub(/[ \t]+$/, "", s); return s }
    /^images:/ { inimages=1; next }
    inimages && /^[A-Za-z]/ { finish(); inimages=0 }
    inimages && /^[ \t]*-[ \t]/ {
      # An entry may be indented under `images:` (valid YAML, and what a
      # formatter produces); matching only a dash in column zero left such a
      # list unread, so a tag-only image under it passed.
      finish(); inentry=1; line=$0; sub(/^[ \t]*-[ \t]+/, "  ", line)
      if (line ~ /^[ \t]*[{]/) { printf "✗ %s: flow-style image entry %s cannot be checked; write it as a block mapping\n", file, line; bad=1; inentry=0; next }
      $0=line
    }
    inimages && inentry && /^[ \t]+name:/ { name=val($0) }
    inimages && inentry && /^[ \t]+newTag:/ { tag=val($0) }
    inimages && inentry && /^[ \t]+digest:/ { digest=val($0) }
    END { finish(); exit bad }
  ' "$f") || failed=1
  [ -n "$out" ] && echo "$out"
done

if [ $failed -ne 0 ]; then
  echo "Attestation validation failed"
  exit 1
fi

echo "All digests in kustomization.yaml files passed attestation checks"
exit 0
