#!/usr/bin/env bash
# create-provenance-notes.sh PROJECT
#
# Creates, once, the three Container Analysis notes the deploy pipeline attaches
# build provenance, an SBOM reference and the image scan result to
# (R12-CICD-10088, R12-CICD-9108, decisions 33.384
# and 33.409), from the committed note files in infrastructure/provenance/notes/.
# A PERSON runs this, with their own identity, in the build project: the
# pipeline's account holds no right to create a note, on purpose. The provider
# cannot declare these notes (google_container_analysis_note takes only an
# attestation authority), which is why this script exists. Run it again and it
# changes nothing: a note that exists is read, its kind checked, and left alone.
#
# Each note's kind is output only, set by which detail its body carries
# (`build` gives BUILD, `sbomReference` gives SBOM_REFERENCE), so the script
# reads each note back and refuses unless the service reports the kind the
# note's name promises. Run docs/ops/provenance-notes.md's steps in order.
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: $0 PROJECT" >&2
  exit 2
fi
project=$1
if ! [[ "$project" =~ ^[a-z][a-z0-9-]{4,28}[a-z0-9]$ ]]; then
  echo "'$project' is not a project id; the notes belong in the build project (project_id in infrastructure/environments/dev/terraform.tfvars)." >&2
  exit 2
fi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
notes_dir="${NOTES_DIR:-$here/../infrastructure/provenance/notes}"
token="$(gcloud auth print-access-token)"
api="https://containeranalysis.googleapis.com/v1/projects/${project}"

expected_kind() {
  case "$1" in
    qip-build-provenance) echo BUILD ;;
    qip-build-sbom) echo SBOM_REFERENCE ;;
    qip-build-scan) echo DSSE_ATTESTATION ;;
    *)
      echo "no kind is known for the note file '$1'; only qip-build-provenance, qip-build-sbom and qip-build-scan are created." >&2
      exit 2
      ;;
  esac
}

found=0
for file in "$notes_dir"/*.json; do
  [ -e "$file" ] || continue
  found=$((found + 1))
  id="$(basename "$file" .json)"
  want="$(expected_kind "$id")"
  if existing="$(curl -fsS --max-time 60 -H "Authorization: Bearer ${token}" "${api}/notes/${id}")"; then
    echo "projects/${project}/notes/${id} already exists; left alone."
  else
    curl -fsS --max-time 60 -X POST -H "Authorization: Bearer ${token}" \
      -H "Content-Type: application/json" --data "@${file}" \
      "${api}/notes?noteId=${id}" >/dev/null
    existing="$(curl -fsS --max-time 60 -H "Authorization: Bearer ${token}" "${api}/notes/${id}")" || {
      echo "projects/${project}/notes/${id} was created and cannot be read back." >&2
      exit 1
    }
    echo "projects/${project}/notes/${id} created."
  fi
  got="$(jq -r '.kind // ""' <<<"$existing")"
  if [ "$got" != "$want" ]; then
    echo "projects/${project}/notes/${id} is kind '${got}', not ${want}; nothing attaches to a note of the wrong kind. Delete it by hand and run this again, or name the right note." >&2
    exit 1
  fi
done
if [ "$found" -ne 3 ]; then
  echo "expected the three note files in $notes_dir, found $found." >&2
  exit 1
fi
echo "all three notes exist with their kinds."
