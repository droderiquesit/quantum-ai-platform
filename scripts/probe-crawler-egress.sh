#!/usr/bin/env bash
# R12-SEC-10013, the crawler half: a runnable probe of the outbound path of
# every Cloud Run revision that crawls.
#
# Why this is a script and not a Terraform connectivity test. The root's
# connectivity tests (infrastructure/terraform/main.tf, above
# `local.connectivity_tests`) take their source from a module output, and a
# Cloud Run revision is not one: the RunService manifests under
# infrastructure/gitops/envs/<env>/ own the services, Config Connector names
# each revision when it reconciles, and the zone rules bind the revision by
# the network tag on its VPC interface. A test from a bare address in the
# zone's subnet would analyse a path no rule governs. So the source is read
# where it is committed, the manifest, and only the revision's name is asked
# of the live service.
#
# What crawls. Every RunService whose template carries the `qip-egress`
# sidecar (ADR 0024): the deep brain, which polls the catalogued research
# connectors until ADR 0144's scout job exists, and the API. A workload
# without the sidecar has no outbound path to probe and is not a crawler.
#
# Per crawling service, two Network Intelligence Center connectivity tests
# from its latest ready revision, with the same destinations the root's own
# tests use (the root output `crawler_egress_probe`):
#
#   <service>-to-google-apis   the restricted VIP on 443, expected REACHABLE
#   <service>-to-internet      a public address on 443, expected UNREACHABLE
#
# Any other answer fails the probe, AMBIGUOUS and UNDETERMINED included: a
# probe that cannot say whether the direct route is closed has not shown that
# it is. The script prints one line per test and exits 1 on any failure.
#
# Running it creates connectivity tests in the environment's project. That is
# a release act, done by the owner after the apply: see
# docs/blueprint/lanes/wave1204-B23-R12-SEC-10013-release-step.md.
#
#   terraform -chdir=infrastructure/terraform output -json crawler_egress_probe \
#     > /tmp/crawler-egress-probe.json
#   scripts/probe-crawler-egress.sh dev /tmp/crawler-egress-probe.json
#
# Refuses prod (no workflow or script here changes prod; a human does), an
# environment with no crawling manifest, a destinations file missing either
# address, and a service with no ready revision, before any test is created.
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 <dev|test|stage> <crawler_egress_probe.json>" >&2
  exit 2
fi
environment="$1"
destinations="$2"

case "$environment" in
  dev | test | stage) ;;
  prod)
    echo "refusing: prod is never changed from this repository's scripts; a person runs the probe there" >&2
    exit 1
    ;;
  *)
    echo "refusing: unknown environment '$environment'; expected dev, test or stage" >&2
    exit 1
    ;;
esac

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
manifests="$root/infrastructure/gitops/envs/$environment"

field() {
  # A flat JSON object's string value, by key: the output is two addresses
  # and a port, and refusing anything else is the point.
  sed -n "s/.*\"$1\"[[:space:]]*:[[:space:]]*\"\([0-9.]*\)\".*/\1/p" "$destinations" | head -n 1
}

if [[ ! -s "$destinations" ]]; then
  echo "refusing: $destinations is missing or empty; write it from the root output crawler_egress_probe" >&2
  exit 1
fi
google_apis="$(field google_apis_address)"
internet="$(field forbidden_destination)"
if [[ -z "$google_apis" || -z "$internet" ]]; then
  echo "refusing: $destinations names no google_apis_address or no forbidden_destination" >&2
  exit 1
fi

crawlers=()
for manifest in "$manifests"/*.yaml; do
  [[ -f "$manifest" ]] || continue
  grep -q '^kind: RunService$' "$manifest" || continue
  # The sidecar in any container form YAML allows: a block entry, a
  # flow mapping on one line (`- {name: qip-egress, image: ...}`), keys
  # reordered (`- image: ...` then `name: qip-egress`), quoted or not.
  # A fixed indentation once let a reformatted manifest hide a crawler.
  grep -Eq "(^|[[:space:]{,-])name:[[:space:]]*[\"']?qip-egress[\"']?[[:space:]]*([,}]|\$)" "$manifest" || continue
  crawlers+=("$manifest")
done
if [[ ${#crawlers[@]} -eq 0 ]]; then
  echo "refusing: no RunService under $manifests carries the qip-egress sidecar, so nothing crawls there" >&2
  exit 1
fi

# Resolve every source before creating anything, so a missing revision
# refuses the whole probe rather than leaving half of it run.
sources=()
for manifest in "${crawlers[@]}"; do
  service="$(sed -n 's/^  name: \(.*\)$/\1/p' "$manifest" | head -n 1)"
  project="$(sed -n 's/^    cnrm.cloud.google.com\/project-id: \(.*\)$/\1/p' "$manifest" | head -n 1)"
  region="$(sed -n 's/^  location: \(.*\)$/\1/p' "$manifest" | head -n 1)"
  if [[ -z "$service" || -z "$project" || -z "$region" ]]; then
    echo "refusing: $manifest does not name its service, project and location" >&2
    exit 1
  fi
  revision="$(gcloud run services describe "$service" --project "$project" --region "$region" \
    --format 'value(status.latestReadyRevisionName)')"
  if [[ -z "$revision" ]]; then
    echo "refusing: $service has no ready revision in $project; there is no crawler to probe" >&2
    exit 1
  fi
  sources+=("$service|$project|projects/$project/locations/$region/revisions/$revision")
done

run="${PROBE_RUN_ID:-$(date -u +%Y%m%d%H%M%S)}"
failed=0
for entry in "${sources[@]}"; do
  IFS='|' read -r service project uri <<<"$entry"
  for probe in "google-apis|$google_apis|REACHABLE" "internet|$internet|UNREACHABLE"; do
    IFS='|' read -r kind address expect <<<"$probe"
    test_name="$service-to-$kind-$run"
    gcloud network-management connectivity-tests create "$test_name" \
      --project "$project" \
      --source-cloud-run-revision "$uri" \
      --destination-ip-address "$address" \
      --destination-port 443 \
      --protocol TCP \
      --labels "expect=$(tr '[:upper:]' '[:lower:]' <<<"$expect"),requirement=r12-sec-10013" >/dev/null
    result="$(gcloud network-management connectivity-tests describe "$test_name" \
      --project "$project" --format 'value(reachabilityDetails.result)')"
    if [[ "$result" == "$expect" ]]; then
      verdict=ok
    else
      verdict=FAILED
      failed=1
    fi
    echo "$verdict $test_name source=$uri destination=$address:443 expected=$expect result=${result:-none}"
  done
done

if [[ $failed -ne 0 ]]; then
  echo "probe failed: a crawler's outbound path is not what the zone rules declare (R12-SEC-10013)" >&2
  exit 1
fi
echo "probe passed: every crawler reaches Google APIs and no direct route to the internet"
