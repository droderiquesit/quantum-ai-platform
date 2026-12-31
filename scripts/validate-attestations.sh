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
# A kustomization this script cannot read is refused rather than passed. The
# reader once passed a tag-only image four ways (R12-CICD-8030): a quoted or
# space-before-colon `images` key, a bare `-` list entry with its keys on the
# next lines, a byte-order mark before the first key, and a quoted `newTag`
# key. Each now parses; a top-level key that reads as `images` once quotes and
# spaces are removed, but in a spelling this reader does not understand
# (another case, a `?` complex key, an escape inside quotes), is refused.
#
# `TO-PIN` marks an image nobody has built. It stays until a digest from
# vendor.yml's or deploy.yml's attested run replaces it, and it is accepted
# only in a tree being checked as a whole. With `--deploy <env>`, the overlays
# a deploy of <env> reads (gitops/envs/<env> and bootstrap overlays/<env>) must
# hold no TO-PIN: a placeholder there asks the cluster to run bytes that do not
# exist, and Binary Authorization would refuse it anyway, later and less
# legibly.
#
# Run from the repository root (CI does); the tests run it from a fixture root.

deploy_env=""
case "${1:-}" in
  '') ;;
  --deploy)
    deploy_env="${2:-}"
    if [[ ! $deploy_env =~ ^[a-z][a-z0-9-]*$ ]]; then
      echo "usage: validate-attestations.sh [--deploy <environment>]" >&2
      exit 2
    fi
    ;;
  *)
    echo "usage: validate-attestations.sh [--deploy <environment>]" >&2
    exit 2
    ;;
esac

failed=0
shopt -s nullglob
# Every kustomization the GitOps tree holds, found rather than globbed: a
# fixed glob left kargo/, argocd/ and bootstrap/*/base unread, so a tag-only
# image added there passed. A file with no `images:` block prints nothing.
files=()
while IFS= read -r f; do files+=("$f"); done < <(find infrastructure/gitops \( -name 'kustomization.yaml' -o -name 'kustomization.yml' -o -name 'Kustomization' \) -type f 2>/dev/null | LC_ALL=C sort)

for f in "${files[@]}"; do
  # Whether a deploy of the named environment reads this file.
  reads_deploy=0
  if [[ -n $deploy_env ]] && [[ $f == */envs/$deploy_env/* || $f == */overlays/$deploy_env/* ]]; then
    reads_deploy=1
  fi
  out=$(awk -v file="$f" -v deploy="$reads_deploy" '
    function finish() {
      if (inentry) {
        if (tag != "") { printf "✗ %s: image %s names a tag (newTag: %s); a tag is mutable, pin a digest\n", file, name, tag; bad=1 }
        if (digest == "") { printf "✗ %s: image %s has no digest; a tag-only reference is refused\n", file, name; bad=1 }
        else if (digest == "TO-PIN" && deploy == 1) { printf "✗ %s: image %s is TO-PIN in an overlay a deploy reads; pin the digest the attested build produced\n", file, name; bad=1 }
        else if (digest == "TO-PIN") { printf "✓ %s: %s TO-PIN marker allowed (unbuilt image)\n", file, name }
        else if (digest !~ /^sha256:[a-f0-9]{64}$/) { printf "✗ %s: image %s has invalid digest %s\n", file, name, digest; bad=1 }
        else { printf "✓ %s: %s digest has valid format\n", file, name }
      }
      inentry=0; name=""; tag=""; digest=""; seentag=0; seendigest=0
    }
    # A key as it is written, quotes and spaces before the colon included.
    function key(k) { return "^[ \t]+[\"\047]?" k "[\"\047]?[ \t]*:" }
    function val(s) { sub(/^[^:]*:[ \t]*/, "", s); sub(/[ \t]+#.*$/, "", s); gsub(/["\047]/, "", s); sub(/[ \t]+$/, "", s); return s }
    # A byte-order mark in front of the first key hid `images:` from the
    # anchored patterns below, so the whole block went unread; and a carriage
    # return left the closing `images:` looking like text after the colon.
    FNR == 1 { sub(/^\357\273\277/, "") }
    { sub(/\r$/, "") }
    # The one spelling of the key this reader understands, once quotes and
    # spaces before the colon are allowed: images:, "images":, \047images\047 :.
    /^[\"\047]?images[\"\047]?[ \t]*:[ \t]*(#.*)?$/ { inimages=1; next }
    /^[\"\047]?images[\"\047]?[ \t]*:/ {
      if ($0 ~ /^[\"\047]?images[\"\047]?[ \t]*:[ \t]*\[\][ \t]*(#.*)?$/) { next }
      printf "✗ %s: images written inline (%s) cannot be checked; write it as a block list\n", file, $0; bad=1; next
    }
    # A top-level key that is `images` in some spelling this reader does not
    # understand: another case, a `?` complex key, an escape inside quotes.
    # Refused, because an images list it cannot read is an images list it
    # cannot vouch for.
    /^[^ \t#-]/ {
      probe=tolower($0); gsub(/[\"\047 \t]/, "", probe)
      if (!($0 ~ /^[\"\047]?images[\"\047]?[ \t]*:/) && (probe ~ /^images:/ || ($0 ~ /^\?/ && probe ~ /images/))) {
        printf "✗ %s: a top-level key reads as images but not in a spelling this check can parse (%s); write it as images:\n", file, $0; bad=1; next
      }
      # An escape inside a quoted key can spell `images` without the word
      # appearing in the text; nothing in a kustomization needs one, so a
      # reader that cannot decode it refuses it.
      if ($0 ~ /^[\"\047][^\"\047]*\\[^\"\047]*[\"\047]/) {
        printf "✗ %s: a top-level key uses an escape this check cannot decode (%s), so it cannot rule out an images list\n", file, $0; bad=1; next
      }
    }
    inimages && /^[A-Za-z\"\047?]/ { finish(); inimages=0 }
    inimages && /^[ \t]*-[ \t]*$/ {
      # A bare dash: its keys follow on the next lines.
      finish(); inentry=1; next
    }
    inimages && /^[ \t]*-[ \t]/ {
      # An entry may be indented under `images:` (valid YAML, and what a
      # formatter produces); matching only a dash in column zero left such a
      # list unread, so a tag-only image under it passed.
      finish(); inentry=1; line=$0; sub(/^[ \t]*-[ \t]+/, "  ", line)
      if (line ~ /^[ \t]*[{]/) { printf "✗ %s: flow-style image entry %s cannot be checked; write it as a block mapping\n", file, line; bad=1; inentry=0; next }
      $0=line
    }
    inimages && inentry && $0 ~ key("name") { name=val($0) }
    inimages && inentry && $0 ~ key("newTag") {
      if (seentag) { printf "✗ %s: image %s repeats newTag:\n", file, name; bad=1 }
      seentag=1; tag=val($0)
    }
    inimages && inentry && $0 ~ key("digest") {
      if (seendigest) { printf "✗ %s: image %s repeats digest:; the last one would win\n", file, name; bad=1 }
      seendigest=1; digest=val($0)
    }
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
