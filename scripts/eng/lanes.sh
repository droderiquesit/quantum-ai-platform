#!/usr/bin/env bash
# The tickets of one run, side by side on one machine.
#
#   LANES="1 2" scripts/eng/lanes.sh work|review|publish
#
# An agent mostly waits for its model, so a machine for each ticket stood idle
# while checks queued for one. Each ticket has a lane: its own copy of the
# repository, its own run state and its own folder to hand over. While it is
# written a lane also sees no file and no process of the other, because both
# run code that a model wrote.
set -euo pipefail

fail() { echo "lanes: $*" >&2; exit 2; }

# What one lane may not see: everything the others own.
hidden() {
  local other
  for other in $2; do
    [[ "${other}" == "$1" ]] || printf -- '--tmpfs\n%s\n--tmpfs\n%s\n' "${RUNNER_TEMP}/lanes/${other}" "${RUNNER_TEMP}/cycle/${other}"
  done
}

lane() {
  local action="$1" n="$2" all="$3" box="${RUNNER_TEMP}/lanes/$2" out="${RUNNER_TEMP}/cycle/$2" code=0 wall=()
  export ALGORIK_LANE="${n}" ALGORIK_ENG_HOME="${box}/home" ALGORIK_TURN="${RUNNER_TEMP}/lanes/turn"
  if [[ "${action}" == work ]]; then
    mapfile -t wall < <(hidden "${n}" "${all}")
    wall=(bwrap --dev-bind / / "${wall[@]}" --unshare-pid --proc /proc --die-with-parent --)
  fi
  (cd "${box}/repo" && exec "${wall[@]}" ./eng cycle "${action}" --folder "${out}") || code=$?
  if [[ "${action}" == review && -d "${out}/reviewed" ]]; then
    mkdir -p "${RUNNER_TEMP}/reviewed"
    mv "${out}/reviewed" "${RUNNER_TEMP}/reviewed/${n}"
  fi
  return "${code}"
}

side_by_side() {
  local action="$1" all="$2" n done="" failed="" pids=()
  for n in ${all}; do
    mkdir -p "${RUNNER_TEMP}/lanes/${n}" "${RUNNER_TEMP}/cycle/${n}"
    cp -R "${GITHUB_WORKSPACE}" "${RUNNER_TEMP}/lanes/${n}/repo"
  done
  for n in ${all}; do
    (set -o pipefail; lane "${action}" "${n}" "${all}" 2>&1 | sed -u "s/^/[lane ${n}] /") &
    pids+=("$!")
  done
  for n in ${all}; do
    if wait "${pids[0]}"; then done="${done:+${done} }${n}"; else failed="${failed} ${n}"; fi
    pids=("${pids[@]:1}")
  done
  # The next job takes the lanes that ended well. This one is still red.
  echo "done=${done}" >> "${GITHUB_OUTPUT}"
  [[ -z "${failed}" ]] || { echo "::error::lane${failed} failed in ${action}"; return 1; }
}

take() {
  local wait
  for wait in 5 20 60 0; do
    if gh run download "${GITHUB_RUN_ID}" --repo "${GITHUB_REPOSITORY}" --name "$1" --dir "${RUNNER_TEMP}/handed-over/$1"; then return 0; fi
    sleep "${wait}"
  done
  echo "the ${1} record is missing; a lane without one is charged its whole limit"
}

# One after the other: both write the same state. The last one asks for the
# next wake, when the whole machine is free and two tickets can share it again.
publish() {
  local all="$1" n seal left code=0 last="${1##* }" sealed="" bare=""
  for n in ${all}; do
    seal="SEAL_${n}"
    if [[ -n "${!seal:-}" ]]; then sealed=1; else bare=1; fi
  done
  mkdir -p "${RUNNER_TEMP}/handed-over"
  [[ -z "${sealed}" ]] || take reviewed
  [[ -z "${bare}" ]] || take cycle
  for n in ${all}; do
    seal="SEAL_${n}" left=cycle
    [[ -z "${!seal:-}" ]] || left=reviewed
    # A lane that never reached the reviewer paid none.
    ALGORIK_LANE="${n}" ALGORIK_ENG_HOME="${RUNNER_TEMP}/publish/${n}" ALGORIK_SEAL="${!seal:-}" \
      ALGORIK_REVIEW="$([[ " ${WORKED:-} " == *" ${n} "* ]] && echo "${REVIEW:-}" || true)" \
      ALGORIK_MORE_LANES="$([[ "${n}" == "${last}" ]] || echo 1)" \
      ./eng cycle publish --folder "${RUNNER_TEMP}/handed-over/${left}/${n}" || code=1
  done
  return "${code}"
}

main() {
  local n
  [[ -n "${LANES:-}" ]] || fail "no lane was given a ticket"
  # The list comes from another job, and it names folders here.
  for n in ${LANES}; do [[ "${n}" =~ ^[1-9]$ ]] || fail "'${n}' is no lane"; done
  case "${1:-}" in
    work | review) side_by_side "$1" "${LANES}" ;;
    publish) publish "${LANES}" ;;
    *) fail "work, review or publish, not '${1:-}'" ;;
  esac
}

main "$@"
