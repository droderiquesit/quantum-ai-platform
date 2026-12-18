#!/bin/bash
#
# The ledger writer's boot image, from the inside (R12-LEDGER-10179,
# R12-LEDGER-7009, decision 33.169).
#
# Runs once, as the startup script of the throwaway machine
# `.github/workflows/image-ledger.yml` creates; the disk it leaves becomes
# the image `ledgerd.boot_image` names. It never runs on a ledger.
#
# `modules/ledgerd/startup.sh.tftpl` verifies the image at every boot: it
# refuses one with no `qip-ledgerd.service`, no `qip-ledger` user, no
# /usr/local/bin/envoy (the ledger's one-host Spanner proxy), no
# /usr/local/bin/qip-fetch-secret (its fabric token) and none of the pinned
# Google roots under /etc/qip/trust. This script creates exactly that — the
# attested binary, the reviewed unit, the attested Envoy, the reviewed secret
# helper, the trust files out of the same attested image, the pinned Ops
# Agent — and runs the same predicates itself, so a bake that would produce an
# image the ledger refuses fails here, on a machine nothing depends on.
#
# Derived from `infrastructure/images/execution-node/provision.sh`, whose
# comments hold the rationale for the shared steps (fetching the payload by
# its digest, the sentinels the workflow waits on, clearing the builder's
# identity). The node's kernel command line and swap removal are not here:
# the ledger needs neither. Its Envoy and secret reader are the node's.

set -euo pipefail

readonly METADATA=http://169.254.169.254/computeMetadata/v1/instance
readonly WORK=/var/tmp/qip-image-bake
readonly MANIFEST=/etc/qip/boot-image-manifest

say() { echo "qip-image-bake: $*" | tee /dev/console >&2 || echo "qip-image-bake: $*" >&2; }

result_ok() { echo "QIP-IMAGE-BAKE-RESULT: OK" | tee /dev/console >&2 || true; }
result_failed() { echo "QIP-IMAGE-BAKE-RESULT: FAILED $*" | tee /dev/console >&2 || true; }

on_failure() {
  local line=$1
  result_failed "at line ${line}"
  say "REFUSING TO BAKE. The disk is left as it is; no image is created from it."
  shutdown -h +1 || poweroff -f || true
  exit 1
}
trap 'on_failure $LINENO' ERR

fail() {
  say "REFUSING TO BAKE: $*"
  return 1
}

metadata() {
  curl -fsS --max-time 20 -H "Metadata-Flavor: Google" "${METADATA}/attributes/$1"
}


say "checking the base image"

command -v python3 >/dev/null 2>&1 || fail "the base image has no python3. the payload is fetched with a python3 program here. Choose a Debian base image that carries python3."
command -v dpkg >/dev/null 2>&1 || fail "the base image has no dpkg; the Ops Agent is installed from a .deb this bake staged."
for tool in curl sha256sum tar; do
  command -v "$tool" >/dev/null 2>&1 || fail "the base image has no ${tool}; the payload cannot be fetched, verified or unpacked without it."
done

for runtime in docker containerd podman crio runc; do
  if command -v "$runtime" >/dev/null 2>&1; then
    fail "the base image has ${runtime} installed. §41.4 requires an image with no container runtime, and the node's startup script refuses to start any unit on one. Choose a base without it."
  fi
done


payload_url="$(metadata qip-payload-url)"
payload_sha256="$(metadata qip-payload-sha256)"
provenance="$(metadata qip-provenance)"

[ -n "$payload_url" ] || fail "no qip-payload-url in the instance metadata"
[ -n "$payload_sha256" ] || fail "no qip-payload-sha256 in the instance metadata"

say "fetching the payload"
mkdir -p "$WORK"
cd "$WORK"

python3 - "$payload_url" "${WORK}/payload.tar.gz" <<'PY'
import json, sys, urllib.request

url, destination = sys.argv[1], sys.argv[2]
token_url = ("http://169.254.169.254/computeMetadata/v1/instance/"
             "service-accounts/default/token")
with urllib.request.urlopen(
    urllib.request.Request(token_url, headers={"Metadata-Flavor": "Google"}),
    timeout=20,
) as response:
    token = json.loads(response.read().decode("utf-8"))["access_token"]
if not token:
    sys.exit("the metadata server returned no access_token; the builder has no identity")
request = urllib.request.Request(url, headers={"Authorization": "Bearer %s" % token})
with urllib.request.urlopen(request, timeout=600) as response, open(destination, "wb") as out:
    while True:
        chunk = response.read(1 << 20)
        if not chunk:
            break
        out.write(chunk)
PY

echo "${payload_sha256}  ${WORK}/payload.tar.gz" | sha256sum -c - \
  || fail "the payload does not hash to what the runner staged. Either the object changed under the bake or the download truncated; nothing is installed from bytes that are not the reviewed ones."

mkdir -p "${WORK}/payload"
tar -xzf "${WORK}/payload.tar.gz" -C "${WORK}/payload"
cd "${WORK}/payload"

[ -f MANIFEST.sha256 ] || fail "the payload carries no MANIFEST.sha256"
sha256sum -c MANIFEST.sha256 \
  || fail "a file in the payload does not match the manifest the runner wrote"


say "installing the ledger"
# The unit runs as this user, and the startup script chowns the fabric token
# to it; a login shell is never needed, so none is given.
id -u qip-ledger >/dev/null 2>&1 \
  || useradd --system --no-create-home --shell /usr/sbin/nologin qip-ledger
install -D -m 0755 -o root -g root qip-ledgerd /usr/local/bin/qip-ledgerd
install -D -m 0644 -o root -g root qip-ledgerd.service /etc/systemd/system/qip-ledgerd.service
install -D -m 0755 -o root -g root envoy /usr/local/bin/envoy
install -D -m 0755 -o root -g root qip-fetch-secret /usr/local/bin/qip-fetch-secret
say "installing the trust files"
install -d -m 0755 -o root -g root /etc/qip/trust
if [ -d trust ]; then
  find trust -maxdepth 1 -type f -exec install -m 0444 -o root -g root {} /etc/qip/trust/ \;
fi
say "installing the ops agent"
dpkg -i ./google-cloud-ops-agent.deb
systemctl enable google-cloud-ops-agent.service
systemctl stop google-cloud-ops-agent.service || true
say "running the ledger's own image checks"
for runtime in docker containerd podman crio runc; do
  command -v "$runtime" >/dev/null 2>&1 && fail "${runtime} appeared during provisioning."
done
[ -x /usr/local/bin/qip-ledgerd ] || fail "/usr/local/bin/qip-ledgerd is not executable"
[ -x /usr/local/bin/envoy ] || fail "/usr/local/bin/envoy is not executable"
[ -x /usr/local/bin/qip-fetch-secret ] || fail "/usr/local/bin/qip-fetch-secret is not executable"
id -u qip-ledger >/dev/null 2>&1 || fail "the qip-ledger user was not created"
/usr/local/bin/envoy --version >/dev/null \
  || fail "/usr/local/bin/envoy will not run on this base image. It is dynamically linked against glibc; the base is missing something it needs."
systemctl daemon-reload
systemctl cat qip-ledgerd.service >/dev/null 2>&1 \
  || fail "qip-ledgerd.service is not on this image; the ledger's startup script refuses an image without it"
systemctl cat google-cloud-ops-agent.service >/dev/null 2>&1 \
  || fail "google-cloud-ops-agent.service is not on this image"
ls /etc/qip/trust/*.pem >/dev/null 2>&1 \
  || fail "no pinned roots under /etc/qip/trust; the ledger authenticates CA Service and Spanner against them and refuses to start without"
install -d -m 0755 /etc/qip
printf '%s\n' "$provenance" >"$MANIFEST"
echo "payload_sha256=${payload_sha256}" >>"$MANIFEST"
chmod 0444 "$MANIFEST"
cp MANIFEST.sha256 /etc/qip/boot-image-contents.sha256
chmod 0444 /etc/qip/boot-image-contents.sha256
say "clearing the builder's own identity from the disk"
cd /
rm -rf "$WORK"
rm -f /etc/ssh/ssh_host_*
: >/etc/machine-id
rm -f /var/lib/dbus/machine-id
journalctl --rotate >/dev/null 2>&1 || true
journalctl --vacuum-time=1s >/dev/null 2>&1 || true
rm -rf /var/lib/dhcp/* /var/tmp/* /tmp/*
apt-get clean || true
find /var/log -type f -exec truncate -s 0 {} + || true
sync
result_ok
say "done. Shutting down so the disk can be imaged."
shutdown -h +1
