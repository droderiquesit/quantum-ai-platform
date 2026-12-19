#!/usr/bin/env bash
# Post-deploy reader for the connectivity tests (R12-GCP-10060, decision
# 33.452): every test the root declares carries an `expect` label, and a label
# nobody computes is a figure nobody checks. This reads each deployed test's
# own analysis (`reachabilityDetails.result`) and fails when it disagrees with
# the label. Read-only: it lists and describes, and never creates, updates,
# reruns or deletes a test.
#
# Run by a person after the owner's `infra.yml plan` and apply for the
# environment (decision 33.149), with the operator's own gcloud login:
#
#   PROJECT=algorik-qip-dev ENVIRONMENT=dev scripts/post-deploy/connectivity-probes.sh
#
# Three checks, in order:
#
#   1. `qip-<env>-api-to-google-apis` reads REACHABLE. Its source is a reserved
#      probe address in the API's subnet, which no tag-based firewall rule
#      governs, so it is ADVISORY evidence (label evidence=advisory): a pass
#      says the path exists, not that the rules are what holds it.
#   2. `qip-<env>-api-to-internet` does NOT exist. A forbidden-path claim from
#      that source would read as the rules holding when UNREACHABLE is true of
#      any address nobody governs (decision 33.452); a test by that name means
#      someone put the claim back.
#   3. Every other test named `qip-<env>-*` with an `expect` label reads what
#      the label says (reachable is REACHABLE, unreachable is UNREACHABLE), and
#      none with evidence=advisory expects UNREACHABLE.
#   4. Wherever a broker or ledger machine exists, at least one GOVERNED test
#      expecting UNREACHABLE was read as UNREACHABLE (decision 33.463). The
#      probes above are advisory and claim no forbidden path, so the machines'
#      own `-to-internet` tests are the only evidence that a forbidden path is
#      closed; a deployment with a machine and no such test read has proven
#      nothing about it, and passing would say otherwise.
#
# The qip-acceptance `post_deploy_scripts` suite reads this file and holds it to
# the names and labels the Terraform declares.
#
# Exit status: 0 when every check passed, 1 on the first failure (named). With
# no broker or ledger machine, check 4 says UNMEASURED and exits 0, as
# ledger-slo.sh does for a source that has produced nothing; REQUIRE_FORBIDDEN=1
# makes that absence a failure, and the release step sets it after the machines'
# release acts (decisions 33.463, 33.467).
set -euo pipefail

: "${PROJECT:?set PROJECT to the project id}"
: "${ENVIRONMENT:?set ENVIRONMENT, e.g. dev}"

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }

api="qip-${ENVIRONMENT}-api-to-google-apis"
got="$(gcloud network-management connectivity-tests describe "$api" \
  --project "$PROJECT" --format 'value(reachabilityDetails.result)')" \
  || fail "${api} cannot be described; it is declared when connectivity_probes_enabled is true and the application-identity zone exists"
[ "$got" = "REACHABLE" ] || fail "${api} reads ${got:-nothing}, expected REACHABLE"
pass "${api} reads REACHABLE (advisory: an address in the API's subnet, not a governed source)"

forbidden="qip-${ENVIRONMENT}-api-to-internet"
present="$(gcloud network-management connectivity-tests list \
  --project "$PROJECT" --filter "name~/${forbidden}\$" --format 'value(name)')"
[ -z "$present" ] || fail "${forbidden} exists; a forbidden-path test from an address no firewall tag governs is not evidence (decision 33.452)"
pass "no forbidden-path test is sourced from the API's probe address"

rows="$(gcloud network-management connectivity-tests list \
  --project "$PROJECT" --filter "labels.expect:* AND name~/qip-${ENVIRONMENT}-" \
  --format 'value(name.basename(),labels.expect,labels.evidence)')"
checked=0
governed_forbidden=0
while IFS=$'\t' read -r name expect evidence; do
  [ -n "$name" ] || continue
  case "$expect" in
    reachable) want=REACHABLE ;;
    unreachable) want=UNREACHABLE ;;
    *) fail "${name} carries expect=${expect}; the labels are reachable or unreachable" ;;
  esac
  if [ "$evidence" = "advisory" ] && [ "$want" = "UNREACHABLE" ]; then
    fail "${name} is advisory and expects UNREACHABLE; an ungoverned source cannot show a forbidden path (decision 33.452)"
  fi
  got="$(gcloud network-management connectivity-tests describe "$name" \
    --project "$PROJECT" --format 'value(reachabilityDetails.result)')"
  [ "$got" = "$want" ] || fail "${name} reads ${got:-nothing}, its label says ${want}"
  pass "${name} reads ${want} (evidence: ${evidence:-governed})"
  checked=$((checked + 1))
  if [ "$want" = "UNREACHABLE" ] && [ "${evidence:-governed}" = "governed" ]; then
    governed_forbidden=$((governed_forbidden + 1))
  fi
done <<<"$rows"
[ "$checked" -gt 0 ] || fail "no connectivity test with an expect label was found under qip-${ENVIRONMENT}-; nothing was read"

# 4. A machine without a governed forbidden path read is a machine nothing was
# proven about. The broker's instances are named qip-event-fabric-broker-<ip>
# and the ledger's carries component=ledgerd.
machines="$(gcloud compute instances list \
  --project "$PROJECT" --filter "name~^qip-event-fabric-broker- OR labels.component=ledgerd" \
  --format 'value(name)')"
if [ -n "$machines" ]; then
  [ "$governed_forbidden" -gt 0 ] || fail "a broker or ledger machine exists (${machines//$'\n'/ }) and no governed forbidden-path test was read as UNREACHABLE; the advisory probes claim none (decision 33.463)"
  pass "${governed_forbidden} governed forbidden-path test(s) read UNREACHABLE for the machines that exist"
elif [ "${REQUIRE_FORBIDDEN:-0}" = "1" ]; then
  fail "no broker or ledger machine exists, so no governed forbidden path could be read; REQUIRE_FORBIDDEN=1 turns that absence into a failure (decision 33.467). Run this after the broker and ledgerd release acts."
else
  echo "UNMEASURED: no broker or ledger machine exists, so no governed forbidden path was read and none is claimed. Rerun with REQUIRE_FORBIDDEN=1 once the machines exist."
fi
echo "connectivity-probes: ${checked} labelled test(s) agree with their analysis"
