#!/bin/bash
# Write a deployment bundle as an OCI image layout, byte-for-byte reproducible.
#
# usage: oci-layout-bundle.sh <bundle.txt> <out.tar>
#
# The bundle text (one `<name> <registry>/<binary>@sha256:<digest>` line per
# image) becomes the single layer of an image layout: `oci-layout`,
# `index.json`, and `blobs/sha256/<digest>` for the layer, the config and the
# manifest, each blob named by the sha256 of its bytes. Every timestamp,
# owner and ordering is fixed, so the same bundle text is the same tar, and
# the tar's own sha256 can name the registry version (R12-CICD-9107). Anything
# that varied per run (a clock, a uid, a directory order) would give the same
# commit a new version every time and make "an existing version is accepted
# only on a matching digest" refuse a plain re-run.
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: oci-layout-bundle.sh <bundle.txt> <out.tar>" >&2
  exit 2
fi
bundle="$1"
out="$2"
[ -s "$bundle" ] || { echo "the bundle text ${bundle} is missing or empty" >&2; exit 1; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
layout="${work}/layout"
mkdir -p "${layout}/blobs/sha256"

sha() { sha256sum "$1" | cut -d' ' -f1; }
size() { wc -c < "$1" | tr -d ' '; }

# The layer: the bundle text as one file, named deployment-bundle.txt.
mkdir "${work}/rootfs"
cp "$bundle" "${work}/rootfs/deployment-bundle.txt"
tar --sort=name --mtime='@0' --owner=0 --group=0 --numeric-owner \
  --format=ustar -C "${work}/rootfs" -cf "${work}/layer.tar" deployment-bundle.txt
diff_id="$(sha "${work}/layer.tar")"
gzip -n -9 < "${work}/layer.tar" > "${work}/layer.tar.gz"
layer_digest="$(sha "${work}/layer.tar.gz")"
cp "${work}/layer.tar.gz" "${layout}/blobs/sha256/${layer_digest}"

# The config: no entrypoint, no environment, no timestamp. The rootfs's
# diff id is the digest of the uncompressed layer.
printf '{"architecture":"amd64","os":"linux","config":{},"rootfs":{"type":"layers","diff_ids":["sha256:%s"]}}' \
  "$diff_id" > "${work}/config.json"
config_digest="$(sha "${work}/config.json")"
cp "${work}/config.json" "${layout}/blobs/sha256/${config_digest}"

printf '{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"sha256:%s","size":%s},"layers":[{"mediaType":"application/vnd.oci.image.layer.v1.tar+gzip","digest":"sha256:%s","size":%s}]}' \
  "$config_digest" "$(size "${work}/config.json")" "$layer_digest" "$(size "${work}/layer.tar.gz")" \
  > "${work}/manifest.json"
manifest_digest="$(sha "${work}/manifest.json")"
cp "${work}/manifest.json" "${layout}/blobs/sha256/${manifest_digest}"

printf '{"imageLayoutVersion":"1.0.0"}' > "${layout}/oci-layout"
printf '{"schemaVersion":2,"manifests":[{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:%s","size":%s}]}' \
  "$manifest_digest" "$(size "${work}/manifest.json")" > "${layout}/index.json"

tar --sort=name --mtime='@0' --owner=0 --group=0 --numeric-owner --format=ustar \
  -C "$layout" -cf "$out" oci-layout index.json blobs
echo "wrote ${out} (manifest sha256:${manifest_digest})"
