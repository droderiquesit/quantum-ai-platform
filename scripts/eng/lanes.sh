#!/usr/bin/env bash
# The tickets of one run, side by side on one machine.
#
#   LANES="1 2" scripts/eng/lanes.sh work|review|publish
#   scripts/eng/lanes.sh wall FOLDER... -- COMMAND...
#
# With ALGORIK_GIVE_UP_ROOT=1, `work` ends this machine's root once the walls
# stand, and only then lets a lane start.
#
# An agent mostly waits for its model, so a machine for each ticket stood idle
# while checks queued for one. Each ticket has a lane: its own copy of the
# repository, its own run state and its own folder to hand over. While it is
# written a lane also sees no file and no process of the other, because both
# run code that a model wrote.
set -euo pipefail

# Beside the runner's own folder and not in it: a worker may not read that one.
home="$(dirname "${RUNNER_TEMP:-/tmp/none}")/_lanes"

fail() { echo "lanes: $*" >&2; exit 2; }

# What one lane may not see: everything the others own.
hidden() {
  local other
  for other in $2; do
    [[ "${other}" == "$1" ]] || printf '%s\n' "${home}/${other}" "${RUNNER_TEMP}/cycle/${other}"
  done
}

# A command that sees these folders empty and no process but its own. Root
# builds the wall and is given up before the command starts. bubblewrap cannot
# build it: Ubuntu refuses a sandbox inside one of its own, and the agent's
# commands and the candidate's checks each run in theirs.
wall() {
  # By name: the runner's sudo keeps no whole environment.
  local root=(sudo "--preserve-env=$(compgen -e | paste -sd,)")
  [[ "$(id -u)" != 0 ]] || root=()
  # shellcheck disable=SC2016 # expanded inside the wall
  exec "${root[@]}" unshare --mount --pid --fork --kill-child --mount-proc \
    bash -euc 'ids=("--reuid=$1" "--regid=$2") path="$3" home="$4"; shift 4
      while [[ "$1" != -- ]]; do mount -t tmpfs -o mode=755 hidden "$1"; shift; done
      shift
      exec setpriv "${ids[@]}" --init-groups --no-new-privs env PATH="${path}" HOME="${home}" "$@"' \
    wall "$(id -u)" "$(id -g)" "${PATH}" "${HOME}" "$@"
}

lane() {
  local action="$1" n="$2" all="$3" box="${home}/$2" out="${RUNNER_TEMP}/cycle/$2" code=0 behind=()
  export ALGORIK_LANE="${n}" ALGORIK_ENG_HOME="${box}/home" ALGORIK_TURN="${home}/turn"
  if [[ "${action}" == work ]]; then
    mapfile -t behind < <(hidden "${n}" "${all}")
    # shellcheck disable=SC2016 # expanded behind the wall
    behind=(wall "${behind[@]}" -- bash -euc 'touch "$0/ready.$1"; shift
      until [[ -e "$0/go" ]]; do sleep 0.2; done
      [[ "$(< "$0/go")" == go ]] || exit 1
      exec "$@"' "${home}" "${n}")
  fi
  (cd "${box}/repo" && "${behind[@]}" ./eng cycle "${action}" --folder "${out}") || code=$?
  if [[ "${action}" == review && -d "${out}/reviewed" ]]; then
    mkdir -p "${RUNNER_TEMP}/reviewed"
    mv "${out}/reviewed" "${RUNNER_TEMP}/reviewed/${n}"
  fi
  return "${code}"
}

# Root could read any process, the runner's cache token included, and docker is
# root by another name.
give_up_root() {
  [[ "${ALGORIK_GIVE_UP_ROOT:-}" == 1 ]] || return 0
  # Two tickets build on this disk, and none uses these: half of it.
  (sudo rm -rf /usr/local/lib/android /usr/share/dotnet /opt/ghc /usr/local/.ghcup /usr/share/swift /opt/hostedtoolcache/CodeQL > /dev/null 2>&1 &)
  sudo systemctl stop docker.socket docker containerd || true
  sudo find /etc/sudoers.d -type f -exec truncate -s 0 {} + || return 1
  sudo -k
  if sudo -n true 2> /dev/null; then echo "this runner still has root" >&2; return 1; fi
}

# The walls need root and the lanes must not have it, so each lane waits
# behind its wall until root is gone. Without that, none starts.
open_gate() {
  local n tries=300 say=go
  for n in $1; do
    until [[ -e "${home}/ready.${n}" ]] || ((--tries <= 0)); do sleep 0.2; done
  done
  if ((tries <= 0)); then echo "a wall did not stand in time" >&2; say=stop; fi
  give_up_root || say=stop
  echo "${say}" > "${home}/gate"
  mv "${home}/gate" "${home}/go"
}

side_by_side() {
  local action="$1" all="$2" n done="" failed="" pids=()
  for n in ${all}; do
    mkdir -p "${home}/${n}" "${RUNNER_TEMP}/cycle/${n}"
    cp -R "${GITHUB_WORKSPACE}" "${home}/${n}/repo"
  done
  for n in ${all}; do
    (set -o pipefail; lane "${action}" "${n}" "${all}" 2>&1 | sed -u "s/^/[lane ${n}] /") &
    pids+=("$!")
  done
  [[ "${action}" != work ]] || open_gate "${all}"
  for n in ${all}; do
    if wait "${pids[0]}"; then done="${done:+${done} }${n}"; else failed="${failed} ${n}"; fi
    pids=("${pids[@]:1}")
  done
  df -h "${home}" | sed "s/^/[disk] /"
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
  if [[ "${1:-}" == wall ]]; then wall "${@:2}"; fi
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
