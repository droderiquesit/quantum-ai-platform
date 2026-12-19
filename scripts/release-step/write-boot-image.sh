#!/usr/bin/env bash
# Release-step writer for a machine's baked image (R12-GCP-10060, decision
# 33.483): a bake prints the image it made, and this writes that self-link into
# the one `boot_image` line of the named block in an environment's tfvars, the
# way the deploy writes an image digest (R12-CICD-8030). It is a release-step
# act and not an owner act: nothing here is typed by hand, and no image FAMILY
# stands in for the image, because a family is a moving tag and the machine would
# boot whatever it pointed at the day it was recreated.
#
#   scripts/release-step/write-boot-image.sh <block> <self_link> [tfvars]
#
# <block> is `event_fabric_broker`, `ledgerd`, or `execution_nodes.<node id>`
# (for example `execution_nodes.newyork-1`). <self_link> is exactly
# `projects/<project>/global/images/<name>`; the same shape the machine modules
# validate, so a value they would refuse is refused here first. [tfvars]
# defaults to the dev file. Only the block's `boot_image` line changes, and only
# when the block has exactly one; anything else stops with the reason and leaves
# the file as it was.
#
# Exit status: 0 on a write, 1 on a refusal (named).
set -euo pipefail

fail() { echo "FAIL: $*" >&2; exit 1; }

[ "$#" -ge 2 ] && [ "$#" -le 3 ] || fail "usage: write-boot-image.sh <block> <self_link> [tfvars]"
block="$1"
link="$2"
file="${3:-infrastructure/environments/dev/terraform.tfvars}"

[ -f "$file" ] || fail "$file does not exist"
[[ "$block" =~ ^(event_fabric_broker|ledgerd|execution_nodes\.[a-z0-9]+(-[a-z0-9]+)*)$ ]] || fail "block is event_fabric_broker, ledgerd or execution_nodes.<node id>, not '$block'"
[[ "$link" =~ ^projects/[a-z0-9-]+/global/images/[a-z0-9-]+$ ]] || fail "'$link' is not projects/<project>/global/images/<name>; an image family or any other shape is refused (a family is a moving tag)"

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT

awk -v block="$block" -v link="$link" '
  BEGIN { split(block, parts, "."); top = parts[1]; node = parts[2]; state = 0; written = 0 }
  {
    line = $0
    if (state == 0 && line ~ ("^" top " = \\{")) { state = (node == "" ? 2 : 1) }
    else if (state == 1 && line ~ ("^  \"" node "\" = \\{")) { state = 2 }
    else if (state == 2) {
      if (line ~ /^ *boot_image *=/) {
        match(line, /^ */); indent = substr(line, 1, RLENGTH)
        match(line, /boot_image *=/); head = substr(line, 1, RSTART + RLENGTH - 1)
        line = head " \"" link "\""
        written++
      }
      if ((node == "" && line ~ /^\}/) || (node != "" && line ~ /^  \}/)) { state = 3 }
    }
    print line
  }
  END { if (written != 1) { print "wrote " written " boot_image line(s)" > "/dev/stderr"; exit 2 } }
' "$file" > "$tmp" || fail "the '$block' block does not hold exactly one boot_image line in $file; nothing was written"

cat "$tmp" > "$file"
echo "ok: $block boot_image is now $link in $file"
