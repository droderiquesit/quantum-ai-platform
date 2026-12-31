#!/usr/bin/env bash
# R12-GCP-8060 post-deploy check, platform root only (owner decision 32 item 1).
# Run AFTER the owner's infra.yml `up` for dev. Reads the live deployment with
# read-only gcloud calls; reports every failure and exits non-zero if any. The fleet root
# (infrastructure/fleet) is out of scope: it answers 199.36.153.8/30 on purpose
# under ADR 0102. Not run by the builder: it needs a deployed dev project.
set -euo pipefail
P=${PROJECT:-algorik-qip-dev}
fail=0

# 1. Every platform subnet has Private Google Access. The fleet subnet is the
#    fleet root's and is skipped by name. Node, standby and builder subnets
#    are not in dev's plan, so none is expected here.
rows=$(gcloud compute networks subnets list --project "$P" \
  --format='csv[no-heading](name,privateIpGoogleAccess)')
[ -n "$rows" ] || { echo "FAIL: no subnets listed"; exit 1; }
while IFS=, read -r name pga; do
  case "$name" in fleet-*) continue ;; esac
  [ "$pga" = "True" ] || { echo "FAIL: subnet $name privateIpGoogleAccess=$pga"; fail=1; }
done <<<"$rows"

# 2. Each platform googleapis zone is private and answers the restricted VIP.
for z in qip-dev-googleapis qip-dev-data-googleapis qip-dev-engineering-googleapis; do
  vis=$(gcloud dns managed-zones describe "$z" --project "$P" --format='value(visibility)')
  [ "$vis" = "private" ] || { echo "FAIL: $z visibility=$vis"; fail=1; }
  # A private zone bound to no network answers nobody; the plan-level test
  # holds *which* network, this holds that one is attached at all.
  nets=$(gcloud dns managed-zones describe "$z" --project "$P" \
    --format='value(privateVisibilityConfig.networks[].networkUrl)')
  [ -n "$nets" ] || { echo "FAIL: $z is bound to no network"; fail=1; }
  recs=$(gcloud dns record-sets list --zone "$z" --project "$P" \
    --format='csv[no-heading](name,type,rrdatas.list())')
  # Each address is matched whole, between the field comma or a list
  # semicolon and the next one or the line's end: an unanchored match let
  # 199.36.153.40 stand in for 199.36.153.4.
  for ip in 199.36.153.4 199.36.153.5 199.36.153.6 199.36.153.7; do
    grep -Eq "^restricted\.googleapis\.com\.,A,(.*;)?${ip//./\\.}(;|$)" <<<"$recs" \
      || { echo "FAIL: $z lacks $ip"; fail=1; }
  done
  grep -q '^\*.googleapis.com.,CNAME,restricted.googleapis.com.' <<<"$recs" \
    || { echo "FAIL: $z wildcard is not a CNAME to restricted.googleapis.com."; fail=1; }
  if grep -Eq '(,|;)199\.36\.153\.(8|9|10|11)(;|$)' <<<"$recs"; then
    echo "FAIL: $z answers the private VIP"; fail=1
  fi
done
[ "$fail" = 0 ] && echo "R12-GCP-8060: platform root answers the restricted VIP with Private Google Access"
exit "$fail"
