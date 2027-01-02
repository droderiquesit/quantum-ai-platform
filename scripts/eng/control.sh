#!/usr/bin/env bash
# One control from algorik-control.yml. The inputs arrive as environment
# variables and are passed on as single arguments, never evaluated. `./eng`
# decides whether the person who pressed the button may do it.
set -uo pipefail

need() { [[ -n "$2" ]] || { echo "fill in '$1' for ${COMMAND}"; exit 2; }; }

case "${COMMAND}" in
  status) set -- status ;;
  doctor) set -- doctor --mode unattended ;;
  backlog-preview) set -- backlog preview ;;
  backlog-start) set -- backlog start ;;
  submit) need issue "${ISSUE}"; set -- objective submit --scope "${SCOPE}" --issue "${ISSUE}" ;;
  withdraw) need objective "${OBJECTIVE}"; set -- objective withdraw --objective "${OBJECTIVE}" ;;
  start)
    need objective "${OBJECTIVE}"
    set -- start --objective "${OBJECTIVE}" --record-only
    if [[ "${UNTIL_COMPLETE}" == "true" ]]; then set -- "$@" --until-complete; else set -- "$@" --once; fi
    [[ "${HOLD_CLEANUP}" != "true" ]] || set -- "$@" --hold-cleanup ;;
  resume) set -- resume; [[ -z "${OBJECTIVE}" ]] || set -- "$@" --objective "${OBJECTIVE}" ;;
  pause) set -- pause; [[ -z "${OBJECTIVE}" ]] || set -- "$@" --objective "${OBJECTIVE}" ;;
  drain) set -- drain ;;
  continuous-status) set -- continuous status ;;
  continuous-check) set -- continuous install --check ;;
  continuous-install) set -- continuous install ;;
  continuous-disable) set -- continuous disable ;;
  cleanup-enable) set -- cleanup enable --owned-merged-only ;;
  cleanup-disable) set -- cleanup disable ;;
  branches-preview) set -- branches merged ;;
  branches-remove)
    need branches "${BRANCHES}"
    read -ra names <<<"${BRANCHES}"
    set -- branches merged --apply "${names[@]/#/--branch=}" ;;
  project-preview) set -- project reconcile --dry-run ;;
  project-sync) set -- project sync ;;
  project-apply) set -- project reconcile --apply ;;
  *) echo "no command '${COMMAND}'"; exit 2 ;;
esac

# 4 is "blocked", which includes losing a race to write the shared state.
for wait in 5 15 0; do
  ./eng "$@" 2>&1
  code=$?
  [[ "${code}" -eq 4 && "${wait}" -gt 0 ]] || exit "${code}"
  echo "retrying in ${wait}s"
  sleep "${wait}"
done
