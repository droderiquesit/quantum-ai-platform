#!/bin/bash
# Publish files to a generic Artifact Registry repository, each version named
# by the sha256 of its bytes.
#
# usage: publish-to-registry.sh <repository> <package> <file>
#        publish-to-registry.sh --crates <repository> <directory-of-.crate-files>
#
# environment: GCP_PROJECT, GCP_REGION; optionally PACKAGE_PREFIX, put before
# every package name (the deploy's marking step uses `released-`, so a version a
# deployed release names is also held under a package the cleanup policy keeps).
#
# The version is `sha256-<hex of the file>` (R12-CICD-9107, owner ruling of
# 2026-11-29). A version named for a commit can be re-uploaded with different
# bytes by a re-run on a dirty runner, and the repository would say nothing;
# a version named for its bytes cannot hold anything else, and a version that
# already exists is accepted only after its stored file is read back and hashes
# to the same digest. Upload and read-back are one path, so a fresh upload is
# checked as hard as a re-run, and a repository that returns other bytes under
# the name (a replaced file, a truncated store) is refused, not skipped.
#
# The summary table goes to $GITHUB_STEP_SUMMARY when set.
set -euo pipefail

: "${GCP_PROJECT:?GCP_PROJECT is required}"
: "${GCP_REGION:?GCP_REGION is required}"
summary="${GITHUB_STEP_SUMMARY:-/dev/null}"

publish() {
  local repository="$1" package="$2" file="$3"
  [ -f "$file" ] || { echo "no file ${file} to publish" >&2; return 1; }
  local hash version name scratch
  package="${PACKAGE_PREFIX:-}${package}"
  hash="$(sha256sum "$file" | cut -d' ' -f1)"
  version="sha256-${hash}"
  name="$(basename "$file")"

  if gcloud artifacts versions describe "$version" \
       --package="$package" --repository="$repository" \
       --location="$GCP_REGION" --project="$GCP_PROJECT" >/dev/null 2>&1; then
    echo "${repository}/${package} already holds ${version}; reading it back."
  else
    gcloud artifacts generic upload \
      --project="$GCP_PROJECT" --location="$GCP_REGION" \
      --repository="$repository" --package="$package" \
      --version="$version" --source="$file"
  fi

  scratch="$(mktemp -d)"
  gcloud artifacts generic download \
    --project="$GCP_PROJECT" --location="$GCP_REGION" \
    --repository="$repository" --package="$package" \
    --version="$version" --name="$name" --destination="$scratch"
  local stored
  stored="$(sha256sum "${scratch}/${name}" 2>/dev/null | cut -d' ' -f1 || true)"
  rm -rf "$scratch"
  if [ "$stored" != "$hash" ]; then
    echo "${repository}/${package} ${version} holds bytes that hash to '${stored}', not ${hash}; refusing to accept it." >&2
    return 1
  fi
  echo "| ${repository} | ${package} | ${version} | read back |" >> "$summary"
}

case "${1:-}" in
  --crates)
    repository="${2:?usage: publish-to-registry.sh --crates <repository> <directory>}"
    directory="${3:?usage: publish-to-registry.sh --crates <repository> <directory>}"
    shopt -s nullglob
    crates=("${directory}"/*.crate)
    if [ "${#crates[@]}" -eq 0 ]; then
      echo "no .crate files in ${directory}; nothing was packaged" >&2
      exit 1
    fi
    for crate in "${crates[@]}"; do
      stem="$(basename "$crate" .crate)"
      package="${stem%-[0-9]*}"
      publish "$repository" "$package" "$crate"
    done
    ;;
  '' | --*)
    echo "usage: publish-to-registry.sh <repository> <package> <file> | --crates <repository> <directory>" >&2
    exit 2
    ;;
  *)
    publish "${1}" "${2:?package}" "${3:?file}"
    ;;
esac
