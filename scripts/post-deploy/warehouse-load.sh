#!/usr/bin/env bash
# Post-deploy check for the research warehouse (R12-DATA-8127, decisions 33.95
# and 33.273): after the dev apply with enable_bigquery and enable_cloud_storage
# true and the deployed deep brain's first resolved outcomes, the load job
# landed rows in resolved_outcomes, fed from the staging bucket by batch load
# and not by streaming. Read-only: two queries and one listing. It loads
# nothing; the deep brain's own cycle does that (qip-deepbrain warehouse.rs).
#
# It passes only when (1) the table holds at least MIN_ROWS rows, and (2) the
# staging bucket holds at least one object under the staging prefix, which is
# what a batch load reads. A table with rows and an empty staging prefix would
# mean something other than the load path wrote them (a streaming insert), and
# fails.
#
# Names are the ones the deep brain and Terraform use, and qip-acceptance's
# warehouse_isolation suite fails when any differs from warehouse.rs and
# catalogue.tf, and records the arguments this script passes to bq and gcloud.
#
# Staged objects expire after 7 days (the modules/data lifecycle rule on the
# warehouse-staging/ prefix): run this within a week of the load it checks, or
# the staging half fails for a reason that is not a defect. The table half
# does not expire.
#
# Usage:
#   PROJECT=<project> ENVIRONMENT=dev REGION=us-east4 MIN_ROWS=1 \
#   scripts/post-deploy/warehouse-load.sh
#
# Exit status: 0 when both held, 1 on the first failure (named).
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ENVIRONMENT:?set ENVIRONMENT, for example dev}"
: "${REGION:?set REGION, the bucket and dataset location}"
MIN_ROWS="${MIN_ROWS:-1}"

TABLE="resolved_outcomes"
STAGING_PREFIX="warehouse-staging/"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

[[ "$ENVIRONMENT" =~ ^[a-z][a-z0-9]*$ ]] || fail "ENVIRONMENT is not a plain lowercase name"
[[ "$MIN_ROWS" =~ ^[0-9]+$ && "$MIN_ROWS" -ge 1 ]] || fail "MIN_ROWS must be a whole number of at least 1"

# The two names modules/data and catalogue.tf compute from the environment.
dataset="qip_${ENVIRONMENT}_research"
bucket="qip-${ENVIRONMENT}-segments-${REGION}"

rows="$(bq query --project_id="$PROJECT" --use_legacy_sql=false --format=csv --quiet \
  "SELECT COUNT(*) AS n FROM \`${PROJECT}.${dataset}.${TABLE}\`" | tail -n 1)" \
  || fail "bq could not read ${dataset}.${TABLE}"
[[ "$rows" =~ ^[0-9]+$ ]] || fail "bq returned '${rows}' for the row count of ${dataset}.${TABLE}"
[ "$rows" -ge "$MIN_ROWS" ] \
  || fail "${dataset}.${TABLE} holds ${rows} rows, fewer than ${MIN_ROWS}: no load has landed"
pass "${dataset}.${TABLE} holds ${rows} rows"

staged="$(gcloud storage ls "gs://${bucket}/${STAGING_PREFIX}${TABLE}/" --project "$PROJECT" 2>/dev/null | wc -l)" \
  || staged=0
[ "$staged" -ge 1 ] \
  || fail "gs://${bucket}/${STAGING_PREFIX}${TABLE}/ holds no staged object: the rows did not arrive by batch load from Cloud Storage"
pass "${staged} staged object(s) under gs://${bucket}/${STAGING_PREFIX}${TABLE}/"
