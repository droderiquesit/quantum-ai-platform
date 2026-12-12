#!/usr/bin/env bash
# R12-SEC-9128 (decision 33.307): the evidence that a deployed link runs
# mutual TLS on a workload certificate the CA Service pool issued.
#
# Run after the owner's release step has applied the pool and deployed both
# ends of the closing link (ADR 0112's edge-node <-> fabricd hop: the dev
# newyork-1 execution node and the event-fabric broker). It checks the leaf a
# peer presents against the template security.tf declares, and writes what
# it found to an evidence file a reader can check:
#
#   1. the leaf verifies against the pool's root, and its issuer is that
#      root's subject;
#   2. its lifetime is the template's (maximum_lifetime, 24 hours unless the
#      environment states fewer), allowing CA Service's issuance skew below it
#      and nothing above it;
#   3. its extended key usage carries both serverAuth and clientAuth — mutual
#      TLS needs both ends to present a client-capable leaf;
#   4. it is not a CA.
#
# Any failed check exits 1 and still writes the evidence file, with the
# failure named, so a failed run is a record and not a silence.
#
# Usage, against a live peer:
#   scripts/cas-leaf-evidence.sh --connect HOST:PORT --root-pem ROOT.pem --out EVIDENCE.json
# or against files already captured:
#   scripts/cas-leaf-evidence.sh --leaf LEAF.pem --root-pem ROOT.pem --out EVIDENCE.json
# The root comes from the pool, e.g.
#   gcloud privateca roots describe qip-dev-root --pool=qip-dev-internal \
#     --location=us-east4 --format='value(pemCaCertificates)' > ROOT.pem
# Optional: --lifetime-secs N (the template's lifetime; default the
# variables.tf default of 24 hours), --skew-secs N (default 300).
#
# Needs bash and openssl, and nothing else, so it runs on the execution
# node's image as baked (R12-SEC-9128): no jq, and no gcloud, because the
# pool's roots are already on the node at the path its startup script writes.
# Reads nothing secret: a certificate is public.
set -euo pipefail

# The template's default lifetime: variables.tf's
# max_certificate_lifetime_hours default of 24, in seconds. qip-acceptance's
# cas_leaf_evidence suite holds this figure equal to that default.
DEFAULT_LIFETIME_SECS=86400
DEFAULT_SKEW_SECS=300

leaf="" root="" out="" connect="" lifetime="$DEFAULT_LIFETIME_SECS" skew="$DEFAULT_SKEW_SECS"
while [ $# -gt 0 ]; do
  case "$1" in
    --leaf) leaf="$2"; shift 2 ;;
    --root-pem) root="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --connect) connect="$2"; shift 2 ;;
    --lifetime-secs) lifetime="$2"; shift 2 ;;
    --skew-secs) skew="$2"; shift 2 ;;
    *) echo "cas-leaf-evidence: unknown argument $1" >&2; exit 2 ;;
  esac
done
if [ -z "$root" ] || [ -z "$out" ] || { [ -z "$leaf" ] && [ -z "$connect" ]; }; then
  echo "cas-leaf-evidence: give --root-pem, --out, and --leaf or --connect" >&2
  exit 2
fi

work="$(mktemp -d)"
trap 'rm -rf -- "${work:?}"' EXIT
if [ -n "$connect" ]; then
  # The first certificate the peer presents is its leaf.
  timeout 20 openssl s_client -connect "$connect" -showcerts </dev/null 2>/dev/null \
    | awk '/BEGIN CERTIFICATE/{n++} n==1{print} /END CERTIFICATE/{if(n==1) exit}' >"$work/leaf.pem"
  leaf="$work/leaf.pem"
fi

failures=()
fail() { failures+=("$1"); }

if ! openssl x509 -in "$leaf" -noout >/dev/null 2>&1; then
  fail "no certificate could be read from the leaf"
fi

verify_out="$(openssl verify -CAfile "$root" "$leaf" 2>&1 || true)"
case "$verify_out" in
  *": OK") ;;
  *) fail "the leaf does not verify against the pool root: $verify_out" ;;
esac
issuer="$(openssl x509 -in "$leaf" -noout -issuer -nameopt RFC2253 2>/dev/null | sed 's/^issuer=//')"
root_subject="$(openssl x509 -in "$root" -noout -subject -nameopt RFC2253 2>/dev/null | sed 's/^subject=//')"
[ -n "$issuer" ] && [ "$issuer" = "$root_subject" ] \
  || fail "the leaf's issuer ($issuer) is not the pool root ($root_subject)"

not_before="$(openssl x509 -in "$leaf" -noout -startdate 2>/dev/null | cut -d= -f2)"
not_after="$(openssl x509 -in "$leaf" -noout -enddate 2>/dev/null | cut -d= -f2)"
seconds=0
if [ -n "$not_before" ] && [ -n "$not_after" ]; then
  seconds=$(( $(date -u -d "$not_after" +%s) - $(date -u -d "$not_before" +%s) ))
fi
if [ "$seconds" -gt "$lifetime" ] || [ "$seconds" -lt $(( lifetime - skew )) ]; then
  fail "the leaf lives ${seconds}s; the template issues ${lifetime}s (no more, and no less than ${skew}s of skew below)"
fi

text="$(openssl x509 -in "$leaf" -noout -text 2>/dev/null || true)"
server_auth=false client_auth=false is_ca=true
grep -q 'TLS Web Server Authentication' <<<"$text" && server_auth=true
grep -q 'TLS Web Client Authentication' <<<"$text" && client_auth=true
grep -q 'CA:FALSE' <<<"$text" && is_ca=false
[ "$server_auth" = true ] || fail "the leaf's extended key usage lacks serverAuth"
[ "$client_auth" = true ] || fail "the leaf's extended key usage lacks clientAuth"
[ "$is_ca" = false ] || fail "the leaf is not marked CA:FALSE"

# JSON without jq: every string is escaped here, and every number and
# boolean above is one this script computed.
json_string() {
  local value
  value="$(printf '%s' "$1" | tr -d '\000-\010\013\014\016-\037')"
  value="${value//\\/\\\\}"
  value="${value//\"/\\\"}"
  value="${value//$'\n'/\\n}"
  value="${value//$'\r'/\\r}"
  value="${value//$'\t'/\\t}"
  printf '"%s"' "$value"
}
failures_json="["
separator=""
for failure in "${failures[@]+"${failures[@]}"}"; do
  [ -n "$failure" ] || continue
  failures_json+="${separator}$(json_string "$failure")"
  separator=","
done
failures_json+="]"
passed=true
[ "${#failures[@]}" -eq 0 ] || passed=false
{
  printf '{"row":"R12-SEC-9128","peer":%s,"issuer":%s,"pool_root":%s,' \
    "$(json_string "${connect:-file}")" "$(json_string "$issuer")" "$(json_string "$root_subject")"
  printf '"not_before":%s,"not_after":%s,"lifetime_secs":%s,"template_lifetime_secs":%s,' \
    "$(json_string "$not_before")" "$(json_string "$not_after")" "${seconds:-null}" "$lifetime"
  printf '"server_auth":%s,"client_auth":%s,"is_ca":%s,"failures":%s,"passed":%s}\n' \
    "$server_auth" "$client_auth" "$is_ca" "$failures_json" "$passed"
} >"$out"

if [ "${#failures[@]}" -gt 0 ]; then
  printf 'cas-leaf-evidence: %s\n' "${failures[@]}" >&2
  exit 1
fi
echo "cas-leaf-evidence: the leaf is the pool's, lives the template's ${lifetime}s, and carries serverAuth and clientAuth"
