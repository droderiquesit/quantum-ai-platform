#!/usr/bin/env bash
# R12-GOV-10005 (owner decision 33.322): the post-deploy check that the two
# groups dev's asset-change-reader entitlement names hold people only.
#
# The root refuses a service account as a requester or approver of any
# entitlement (variables.tf, and the gserviceaccount.com validation the
# GOV-10005 patch adds), but it can only read the strings it is given. A
# `group:` is as people-only as its membership, and nothing in this
# repository manages the membership of qip-security-readers or
# qip-security-approvers: an account added to the approvers group approves a
# grant for itself or a peer. This lists both groups' members, expanding
# nested groups, and refuses:
#
#   - any member whose address ends in gserviceaccount.com, compared
#     case-folded (every Google-managed account's address does);
#   - any member Cloud Identity reports as a service account by type;
#   - any nested group it cannot expand, because a member nobody could read
#     is not one anybody checked.
#
# Usage, after infrastructure/foundation is applied (it creates the groups):
#   scripts/security-group-members.sh READERS_GROUP_EMAIL APPROVERS_GROUP_EMAIL
# with the foundation's outputs security_readers_group and
# security_approvers_group, stripped of their `group:` prefix.
#
# Exits 0 when every member reached is a person, 1 naming each refusal, 64
# on a usage error. Reads only: it changes no membership.
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "usage: $0 GROUP_EMAIL [GROUP_EMAIL...]" >&2
  exit 64
fi

# Nesting deeper than this is refused rather than followed, so a membership
# cycle the API failed to stop cannot hold the check open.
max_depth=5
refused=0
declare -A seen=()

refuse() {
  echo "REFUSED: $*" >&2
  refused=1
}

check_group() {
  local group="$1" depth="$2" listing member kind lowered
  if [ -n "${seen[${group,,}]:-}" ]; then
    return
  fi
  seen[${group,,}]=1
  if [ "${depth}" -gt "${max_depth}" ]; then
    refuse "${group} is nested more than ${max_depth} groups deep; its members were not read"
    return
  fi
  if ! listing="$(gcloud identity groups memberships list --group-email="${group}" \
    --format='value(preferredMemberKey.id,type)' 2>/dev/null)"; then
    refuse "${group}'s members could not be listed; a member nobody could read is not one anybody checked"
    return
  fi
  while IFS=$'\t' read -r member kind; do
    [ -z "${member}" ] && continue
    lowered="${member,,}"
    if [[ "${lowered}" == *gserviceaccount.com ]]; then
      refuse "${member} in ${group} is a service account (gserviceaccount.com); only people may request or approve an asset-change elevation"
    elif [ "${kind^^}" = "SERVICE_ACCOUNT" ]; then
      refuse "${member} in ${group} is a service account by type"
    elif [ "${kind^^}" = "GROUP" ]; then
      check_group "${member}" $((depth + 1))
    else
      echo "person: ${member} (${group})"
    fi
  done <<<"${listing}"
}

for group in "$@"; do
  [[ "${group}" =~ ^[^@[:space:]]+@[^@[:space:]]+$ ]] || {
    echo "not a group email: ${group}" >&2
    exit 64
  }
  check_group "${group}" 1
done
exit "${refused}"
