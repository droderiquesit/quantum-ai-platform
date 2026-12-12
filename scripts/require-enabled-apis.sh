#!/usr/bin/env bash
# R12-GOV-10005 (owner decision 33.312): the release step's pre-apply check
# that the APIs the owner enables by hand are on before `infra.yml up` runs.
#
# The infra identity deliberately holds no service-usage admin
# (modules/cicd), so an API the configuration needs and nobody enabled is
# found partway through an apply, as a SERVICE_DISABLED or 403 on the first
# resource under it, after everything before it has been created. Run 127
# stopped that way on the asset feeds. This lists what is enabled, before the
# dispatch, and refuses to continue while any named API is missing.
#
# The terraform side is unaffected by the hand enable:
# `google_project_service` adopts an API that is already enabled without
# calling enable (provider v6.50.0, resourceGoogleProjectServiceCreate:
# "if _, ok := servicesList[srv]; ok { ... return nil }" before
# BatchRequestEnableService), so security.tf's PAM enablement plans a create
# and applies it as an adoption, the way modules/services adopts cloudasset
# and bigquery today.
#
# Usage:
#   scripts/require-enabled-apis.sh PROJECT_ID API [API...]
# e.g. the dev release step:
#   scripts/require-enabled-apis.sh "$PROJECT" cloudasset.googleapis.com \
#     bigquery.googleapis.com privilegedaccessmanager.googleapis.com
#
# Exits 0 when every API is enabled, 1 naming each missing one, 64 on a
# usage error. Reads only: it enables nothing.
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "usage: $0 PROJECT_ID API [API...]" >&2
  exit 64
fi
project="$1"
shift
[[ "${project}" =~ ^[a-z][a-z0-9-]{4,28}[a-z0-9]$ ]] || {
  echo "not a project id: ${project}" >&2
  exit 64
}

enabled="$(gcloud services list --enabled --project="${project}" --format='value(config.name)')"

missing=0
for api in "$@"; do
  [[ "${api}" =~ ^[a-z0-9.-]+\.googleapis\.com$ ]] || {
    echo "not an API name: ${api}" >&2
    exit 64
  }
  if grep -Fxq -- "${api}" <<<"${enabled}"; then
    echo "enabled: ${api}"
  else
    echo "MISSING: ${api} is not enabled on ${project}; enable it by hand (gcloud services enable ${api} --project=${project}) before dispatching infra.yml up" >&2
    missing=1
  fi
done
exit "${missing}"
