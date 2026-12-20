#!/usr/bin/env bash
# Post-deploy check for the desk's shippers (R12-FABRIC-1027, decisions 33.475,
# 33.490, 33.492, 33.512): after the apply that sets `desk_ships_to_fabric`,
# qip-fastbrain and qip-deepbrain, the two services with a path to the broker's
# service address, have a fabric link and have shipped the desk's records over
# it. Read-only: it describes two services and reads their `/metrics`.
#
# What it reads and why not the health body. A brain's health body carries no
# fabric field; its registry does: `qip_desk_ship_configured` (1 when the
# process has a fabric to ship to, 0 when it started without one and its
# records only queue) and `qip_desk_ship_total{outcome}` (`shipped`, `deferred`,
# `fenced`, ...). qip-fastbrain has no egress proxy (ADR 0024), so Cloud
# Monitoring never holds its series; only the service's own `/metrics`,
# read with an identity token for that service, can say.
#
# qip-api is deliberately not read. It has no sanctioned path to control-fabric
# (decision 33.512) and keeps its NOT SHIPPED line, so a check that expected a
# fabric link on it would fail for a decision, not a defect.
#
# Three answers per service:
#   ok          configured and at least one batch shipped
#   UNMEASURED  configured and none shipped yet, or no sample recorded yet.
#               Not a failure (exit 0): a desk that has booked nothing has
#               nothing to ship, and a check that fails before the first record
#               blames the pipeline for the calendar. REQUIRE_CLIENTS=1 turns
#               it into one.
#   FAIL        configured 0 (started without a fabric: URL, token, catalogue or
#               certificate missing), any `fenced` delivery (a newer desk owns the
#               partition), or the service could not be read at all.
#
# Usage:
#   PROJECT=<project> ENVIRONMENT=dev [REGION=us-east4] [REQUIRE_CLIENTS=1] \
#     scripts/post-deploy/fabric-service-clients.sh
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id of the environment}"
: "${ENVIRONMENT:?set ENVIRONMENT to dev, test or stage}"
REGION="${REGION:-us-east4}"
REQUIRE_CLIENTS="${REQUIRE_CLIENTS:-0}"
[[ "$PROJECT" =~ ^[a-z][a-z0-9-]+$ ]] || { echo "FAIL: PROJECT is not a plain project id" >&2; exit 1; }
[[ "$ENVIRONMENT" =~ ^(dev|test|stage)$ ]] || { echo "FAIL: ENVIRONMENT is dev, test or stage" >&2; exit 1; }
[[ "$REGION" =~ ^[a-z]+-[a-z]+[0-9]+$ ]] || { echo "FAIL: REGION is a plain region name" >&2; exit 1; }

# The two services that ship, and nothing else.
SERVICES="fastbrain deepbrain"

fail() { echo "FAIL: $*" >&2; exit 1; }
unmeasured=0

for name in $SERVICES; do
  service="qip-${ENVIRONMENT}-${name}"
  url="$(gcloud run services describe "$service" --project "$PROJECT" --region "$REGION" \
    --format='value(status.url)')" || fail "$service: cannot be described"
  [[ "$url" =~ ^https://[a-z0-9.-]+$ ]] || fail "$service: no https URL ('$url')"
  token="$(gcloud auth print-identity-token --audiences "$url")" || fail "$service: no identity token for $url"
  body="$(curl -sf --max-time 20 -H "Authorization: Bearer ${token}" "${url}/metrics")" \
    || fail "$service: /metrics did not answer 200"
  configured="$(printf '%s\n' "$body" | awk '$1=="qip_desk_ship_configured"{print $2; exit}')"
  shipped="$(printf '%s\n' "$body" | awk '$1 ~ /^qip_desk_ship_total\{/ && $1 ~ /outcome="shipped"/ {s+=$2} END{print s+0}')"
  fenced="$(printf '%s\n' "$body" | awk '$1 ~ /^qip_desk_ship_total\{/ && $1 ~ /outcome="fenced"/ {s+=$2} END{print s+0}')"
  if [ -z "$configured" ]; then
    echo "UNMEASURED: $service has recorded no qip_desk_ship_configured yet"
    unmeasured=1
    continue
  fi
  [ "$configured" = "0" ] && fail "$service started without a fabric (qip_desk_ship_configured 0): its records only queue; check QIP_FABRIC_URL, the token file, the catalogue and the certificate"
  [ "$configured" = "1" ] || fail "$service: qip_desk_ship_configured is '$configured', not 0 or 1"
  [ "${fenced%.*}" -eq 0 ] || fail "$service: $fenced fenced deliveries; a newer desk owns the partition and shipping stopped"
  if [ "${shipped%.*}" -ge 1 ]; then
    echo "ok: $service has a fabric link and shipped $shipped batch(es)"
  else
    echo "UNMEASURED: $service has a fabric link and has not shipped yet"
    unmeasured=1
  fi
done

if [ "$unmeasured" = "1" ] && [ "$REQUIRE_CLIENTS" = "1" ]; then
  fail "a shipper is unmeasured and REQUIRE_CLIENTS=1"
fi
exit 0
