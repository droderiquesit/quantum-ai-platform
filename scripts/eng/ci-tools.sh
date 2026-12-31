#!/usr/bin/env bash
# Install pinned tools on a CI runner, refusing any download whose digest is
# not the committed one.
#
#   scripts/eng/ci-tools.sh nextest actionlint shellcheck cargo-deny
#
# The pins are read from algorik-ci.yml, where scripts/bootstrap-cloud.sh also
# reads them, so a session and a runner cannot test with different versions.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ci="${root}/.github/workflows/algorik-ci.yml"
bin="${HOME}/.cargo/bin"
mkdir -p "${bin}"
scratch="$(mktemp -d)"
trap 'rm -rf "${scratch}"' EXIT

pin() {
  local value
  value="$(sed -n "s/^ *$1: *\"\(.*\)\" *\$/\1/p" "${ci}" | head -1)"
  [[ -n "${value}" ]] || { echo "ci-tools: algorik-ci.yml does not state $1" >&2; return 1; }
  echo "${value}"
}

# get <url> <sha256> <member> [tar flags]: verify first, unpack second.
get() {
  curl -sSfL --retry 3 --max-time 180 -o "${scratch}/archive" "$1"
  echo "$2  ${scratch}/archive" | sha256sum --check --status || { echo "ci-tools: the digest of $1 is not the pinned one" >&2; exit 1; }
  tar -xf "${scratch}/archive" -C "${bin}" --no-same-owner --strip-components="${4:-0}" "$3"
}

for tool in "$@"; do
  case "${tool}" in
    nextest)
      version="$(pin NEXTEST_VERSION)" digest="$(pin NEXTEST_SHA256)"
      get "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${version}/cargo-nextest-${version}-x86_64-unknown-linux-gnu.tar.gz" "${digest}" cargo-nextest ;;
    actionlint)
      version="$(pin ACTIONLINT_VERSION)" digest="$(pin ACTIONLINT_SHA256)"
      get "https://github.com/rhysd/actionlint/releases/download/v${version}/actionlint_${version}_linux_amd64.tar.gz" "${digest}" actionlint ;;
    shellcheck)
      version="$(pin SHELLCHECK_VERSION)" digest="$(pin SHELLCHECK_SHA256)"
      get "https://github.com/koalaman/shellcheck/releases/download/v${version}/shellcheck-v${version}.linux.x86_64.tar.xz" "${digest}" "shellcheck-v${version}/shellcheck" 1 ;;
    cargo-deny)
      version="$(pin CARGO_DENY_VERSION)" digest="$(pin CARGO_DENY_SHA256)"
      get "https://github.com/EmbarkStudios/cargo-deny/releases/download/${version}/cargo-deny-${version}-x86_64-unknown-linux-musl.tar.gz" "${digest}" "cargo-deny-${version}-x86_64-unknown-linux-musl/cargo-deny" 1 ;;
    *) echo "ci-tools: no pin for '${tool}'" >&2; exit 2 ;;
  esac
  echo "ci-tools: ${tool} ${version}, digest matches"
done
[[ -z "${GITHUB_PATH:-}" ]] || echo "${bin}" >> "${GITHUB_PATH}"
