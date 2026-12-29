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
# An empty table is two different facts, and the script tells them apart by one
# number the person running it supplies: EVALUATIONS, the value of the deep
# brain's `qip_belief_evaluations` gauge on its /metrics (how many resolved
# claims it has scored; the computed bound in warehouse_dev_resolution.rs is
# 492 hours). Table empty and EVALUATIONS=0 is UNMEASURED: the load path was
# never exercised, which is not evidence that it works, and it exits 0 saying
# so. Table empty with EVALUATIONS unset or above zero is a failure: outcomes
# were resolved, or nobody can say they were not, and none was loaded.
# REQUIRE_ROWS=1 makes an empty table a failure whatever EVALUATIONS says, for
# the run after a load should have happened.
#
# The window after deploy (R12-DATA-8127, round 5): the committed dev deep
# brain resolves its first claim at 492 hours of feed time, the computed bound
# qip-deepbrain tests/warehouse_dev_resolution.rs records (the first claim
# opens at cycle 2, 12 hours in, with the 20-day horizon of its anomaly kind).
# Dev's 300 s cycle interval advances feed time and wall clock together, so
# WINDOW_HOURS=492 is the same span of wall clock. With DEPLOYED_AT named as
# Unix seconds and at least WINDOW_HOURS before now, REQUIRE_ROWS defaults to
# 1: an empty table then fails even with EVALUATIONS=0, because the computed
# bound has passed with no load. Before that window, or with DEPLOYED_AT
# unset, REQUIRE_ROWS defaults to 0 and the EVALUATIONS rule stands. An
# explicit REQUIRE_ROWS=0 or REQUIRE_ROWS=1 overrides the default.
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
#   [DEPLOYED_AT=<unix seconds>] [EVALUATIONS=<qip_belief_evaluations>] \
#   [REQUIRE_ROWS=1] scripts/post-deploy/warehouse-load.sh
#
# Exit status: 0 when both held or the table is empty with EVALUATIONS=0 and
# REQUIRE_ROWS not 1 (reported UNMEASURED), 1 on the first failure (named).
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ENVIRONMENT:?set ENVIRONMENT, for example dev}"
: "${REGION:?set REGION, the bucket and dataset location}"
MIN_ROWS="${MIN_ROWS:-1}"
EVALUATIONS="${EVALUATIONS:-}"
DEPLOYED_AT="${DEPLOYED_AT:-}"

TABLE="resolved_outcomes"
STAGING_PREFIX="warehouse-staging/"
# The computed bound from qip-deepbrain tests/warehouse_dev_resolution.rs:
# the first claim opens 12 h in with a 480 h (20-day) horizon, 492 h in all.
WINDOW_HOURS=492

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

[[ "$ENVIRONMENT" =~ ^[a-z][a-z0-9]*$ ]] || fail "ENVIRONMENT is not a plain lowercase name"
[[ "$MIN_ROWS" =~ ^[0-9]+$ && "$MIN_ROWS" -ge 1 ]] || fail "MIN_ROWS must be a whole number of at least 1"
[[ -z "$DEPLOYED_AT" || "$DEPLOYED_AT" =~ ^[0-9]+$ ]] || fail "DEPLOYED_AT is a whole number of Unix seconds"
[[ -z "$EVALUATIONS" || "$EVALUATIONS" =~ ^[0-9]+$ ]] || fail "EVALUATIONS is a whole number: the deep brain qip_belief_evaluations gauge"

# The window after deploy: past WINDOW_HOURS from DEPLOYED_AT, an empty table
# is a failure by default even when the deep brain reports no evaluations.
# An explicit REQUIRE_ROWS from the caller always wins.
window_passed=0
if [ -n "$DEPLOYED_AT" ]; then
  now="$(date +%s)"
  if [ $(( now - DEPLOYED_AT )) -ge $(( WINDOW_HOURS * 3600 )) ]; then
    window_passed=1
  fi
fi
default_require="$window_passed"
REQUIRE_ROWS="${REQUIRE_ROWS:-$default_require}"
[[ "$REQUIRE_ROWS" =~ ^[01]$ ]] || fail "REQUIRE_ROWS is 0 or 1"

# The two names modules/data and catalogue.tf compute from the environment.
dataset="qip_${ENVIRONMENT}_research"
bucket="qip-${ENVIRONMENT}-segments-${REGION}"

rows="$(bq query --project_id="$PROJECT" --use_legacy_sql=false --format=csv --quiet \
  "SELECT COUNT(*) AS n FROM \`${PROJECT}.${dataset}.${TABLE}\`" | tail -n 1)" \
  || fail "bq could not read ${dataset}.${TABLE}"
[[ "$rows" =~ ^[0-9]+$ ]] || fail "bq returned '${rows}' for the row count of ${dataset}.${TABLE}"
if [ "$rows" -lt "$MIN_ROWS" ]; then
  if [ "$rows" -eq 0 ] && [ "$REQUIRE_ROWS" != "1" ] && [ "$EVALUATIONS" = "0" ]; then
    echo "UNMEASURED: ${dataset}.${TABLE} is empty and the deep brain reports no evaluations, so no outcome has been resolved to load. The load path has not been exercised; this is not evidence that it works. Rerun with REQUIRE_ROWS=1 once resolved outcomes exist."
    exit 0
  fi
  if [ "$rows" -eq 0 ] && [ "$REQUIRE_ROWS" = "1" ] && [ "$window_passed" = "1" ] && [ "$EVALUATIONS" = "0" ]; then
    fail "${dataset}.${TABLE} holds ${rows} rows, fewer than ${MIN_ROWS}: no load has landed (${WINDOW_HOURS} h after deploy, the computed bound on the first resolved outcome, has passed since DEPLOYED_AT=${DEPLOYED_AT})"
  fi
  fail "${dataset}.${TABLE} holds ${rows} rows, fewer than ${MIN_ROWS}: no load has landed"
fi
pass "${dataset}.${TABLE} holds ${rows} rows"

staged="$(gcloud storage ls "gs://${bucket}/${STAGING_PREFIX}${TABLE}/" --project "$PROJECT" 2>/dev/null | wc -l)" \
  || staged=0
[ "$staged" -ge 1 ] \
  || fail "gs://${bucket}/${STAGING_PREFIX}${TABLE}/ holds no staged object: the rows did not arrive by batch load from Cloud Storage"
pass "${staged} staged object(s) under gs://${bucket}/${STAGING_PREFIX}${TABLE}/"
