#!/usr/bin/env bash
# Install the pinned tools this repository's gates need, in a cloud container.
#
# Why this file exists
# --------------------
# A cloud session starts from a fresh clone on a base image nobody here
# controls. On 2026-12-30 that image carried Rust stable but not the toolchain
# backend/rust-toolchain.toml pins, no cargo-nextest and no Terraform. The
# toolchain arrives by itself, in the middle of the first cargo command, as a
# download nobody asked for; the other two do not arrive at all, so the
# Terraform gates could not run and a session either reported them as skipped
# or did not mention them. A gate that cannot run in the place the work is
# done is a gate that is run by CI alone, twenty minutes later.
#
# What it installs, and from where
# --------------------------------
#   1. the toolchain backend/rust-toolchain.toml names   static.rust-lang.org
#   2. the locked crates this machine's target needs    crates.io
#   3. cargo-nextest, at algorik-ci.yml's version and digest     github.com release asset
#   4. Terraform, at algorik-ci.yml's version                    releases.hashicorp.com
#   --frontend adds `npm ci` for both applications       registry.npmjs.org
#
# Everything is written under $HOME ($HOME/.cargo, $HOME/.rustup,
# $HOME/.local/bin). With --frontend, node_modules is written under frontend/,
# which .gitignore already excludes. Nothing tracked is touched.
#
# One place for each pin
# ----------------------
# The versions are read from .github/workflows/algorik-ci.yml instead of being
# written here a second time: two statements of one version disagree sooner or later,
# and the one a session installs would be the one nobody reviews. Terraform's
# digest is the exception. CI gets Terraform from hashicorp/setup-terraform,
# which verifies the download itself, so no digest is in the workflow. It is
# held below, per version, and a version in algorik-ci.yml with no digest here stops
# the step instead of installing something unchecked.
#
# Modes
#   (none)           install what is missing; exit 1 if a step failed
#   --check          install nothing; exit 1 if something is missing
#   --session-start  for the SessionStart hook: does nothing outside a cloud
#                    session, and always exits 0, because a hook that fails
#                    would cost the session and a missing tool only costs a gate
#   --frontend       also install the frontend's locked packages
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly ROOT
readonly CI_FILE="${ROOT}/.github/workflows/algorik-ci.yml"

# Terraform digests, from releases.hashicorp.com/terraform/<v>/terraform_<v>_SHA256SUMS,
# read 2026-12-30. Add a line when algorik-ci.yml's terraform_version changes.
terraform_digest() {
  case "$1/$2" in
    1.9.8/amd64) echo "186e0145f5e5f2eb97cbd785bc78f21bae4ef15119349f6ad4fa535b83b10df8" ;;
    1.9.8/arm64) echo "f85868798834558239f6148834884008f2722548f84034c9b0f62934b2d73ebb" ;;
    *) return 1 ;;
  esac
}

check_only=0
session_start=0
frontend=0
for argument in "$@"; do
  case "${argument}" in
    --check) check_only=1 ;;
    --session-start) session_start=1 ;;
    --frontend) frontend=1 ;;
    -h | --help) sed -n '2,42p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "bootstrap: unknown argument '${argument}'" >&2; exit 2 ;;
  esac
done

# A person's machine is theirs. The hook mode installs only where the session
# VM says it is one; run the script by hand to install anywhere else.
if [[ "${session_start}" -eq 1 && "${CLAUDE_CODE_REMOTE:-}" != "true" ]]; then
  exit 0
fi

problems=0
say() { echo "bootstrap: $1: $2"; }
problem() { problems=$((problems + 1)); say "$1" "$2"; }

pin() { sed -n "s/^ *$1: *\"\(.*\)\" *\$/\1/p" "${CI_FILE}" | head -1; }

case "$(uname -m)" in
  x86_64) arch="amd64" ;;
  aarch64 | arm64) arch="arm64" ;;
  *) arch="unknown" ;;
esac

scratch="$(mktemp -d)"
readonly scratch
trap 'rm -rf "${scratch}"' EXIT

fetch() { curl -sSfL --retry 3 --retry-delay 2 --max-time 180 -o "$2" "$1"; }

# The first line a tool prints about itself, or nothing. Read into a variable
# and not through `| grep -q`: under pipefail a reader that leaves early can
# fail the pipe, and an installed tool would then be installed again.
installed_version() {
  local text
  text="$("$@" 2>/dev/null || true)"
  printf '%s\n' "${text%%$'\n'*}"
}

# --- 1. Rust toolchain --------------------------------------------------------
step="rust toolchain"
if ! command -v rustup >/dev/null 2>&1; then
  problem "${step}" "rustup is not installed; nothing here can install it safely"
elif (cd "${ROOT}/backend" && rustup show active-toolchain >/dev/null 2>&1); then
  say "${step}" "ok, $(cd "${ROOT}/backend" && rustup show active-toolchain 2>/dev/null | cut -d' ' -f1)"
elif [[ "${check_only}" -eq 1 ]]; then
  problem "${step}" "missing (the one backend/rust-toolchain.toml names)"
elif (cd "${ROOT}/backend" && rustup toolchain install >"${scratch}/rustup.log" 2>&1); then
  say "${step}" "installed, $(cd "${ROOT}/backend" && rustup show active-toolchain 2>/dev/null | cut -d' ' -f1)"
else
  problem "${step}" "FAILED: $(tail -1 "${scratch}/rustup.log")"
fi

# --- 2. Locked crates ---------------------------------------------------------
# For this machine's target only. Without --target, cargo fetches every crate
# in the lockfile, including the ones only a Windows build compiles, and an
# offline check then reports a working machine as incomplete.
step="locked crates"
host="$(cd "${ROOT}/backend" && rustc -vV 2>/dev/null | sed -n 's/^host: //p')"
if [[ -z "${host}" ]]; then
  problem "${step}" "skipped: rustc did not report a host target"
elif [[ "${check_only}" -eq 1 ]]; then
  if (cd "${ROOT}/backend" && cargo fetch --locked --offline --target "${host}" >/dev/null 2>&1); then
    say "${step}" "ok, every crate ${host} needs is on disk"
  else
    problem "${step}" "missing (cargo fetch --locked --offline --target ${host} failed)"
  fi
elif (cd "${ROOT}/backend" && cargo fetch --locked --target "${host}" >"${scratch}/fetch.log" 2>&1); then
  say "${step}" "ok, every crate ${host} needs is on disk"
else
  problem "${step}" "FAILED: $(tail -1 "${scratch}/fetch.log")"
fi

# --- 3. cargo-nextest ---------------------------------------------------------
step="cargo-nextest"
nextest_version="$(pin NEXTEST_VERSION)"
nextest_digest="$(pin NEXTEST_SHA256)"
if [[ -z "${nextest_version}" || -z "${nextest_digest}" ]]; then
  problem "${step}" "algorik-ci.yml no longer states NEXTEST_VERSION and NEXTEST_SHA256; read it and fix this script"
elif [[ "$(installed_version cargo nextest --version)" == "cargo-nextest ${nextest_version} "* ]]; then
  say "${step}" "ok, ${nextest_version}"
elif [[ "${check_only}" -eq 1 ]]; then
  problem "${step}" "missing (${nextest_version})"
elif [[ "${arch}" != "amd64" ]]; then
  problem "${step}" "skipped: algorik-ci.yml pins the x86_64 digest only and this machine is $(uname -m)"
elif fetch "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${nextest_version}/cargo-nextest-${nextest_version}-x86_64-unknown-linux-gnu.tar.gz" "${scratch}/nextest.tar.gz" \
  && echo "${nextest_digest}  ${scratch}/nextest.tar.gz" | sha256sum --check --status \
  && mkdir -p "${HOME}/.cargo/bin" \
  && tar xzf "${scratch}/nextest.tar.gz" -C "${HOME}/.cargo/bin" cargo-nextest; then
  say "${step}" "installed, ${nextest_version}, digest matches algorik-ci.yml"
else
  problem "${step}" "FAILED: download, digest check or unpack of ${nextest_version}"
fi

# --- 4. Terraform -------------------------------------------------------------
step="terraform"
terraform_version="$(pin terraform_version)"
if [[ -z "${terraform_version}" ]]; then
  problem "${step}" "algorik-ci.yml no longer states terraform_version; read it and fix this script"
elif [[ "$(installed_version terraform version)" == "Terraform v${terraform_version}" ]]; then
  say "${step}" "ok, ${terraform_version}"
elif [[ "${check_only}" -eq 1 ]]; then
  problem "${step}" "missing (${terraform_version})"
elif ! digest="$(terraform_digest "${terraform_version}" "${arch}")"; then
  problem "${step}" "refused: no digest in this script for ${terraform_version} on ${arch}; add one before installing"
elif fetch "https://releases.hashicorp.com/terraform/${terraform_version}/terraform_${terraform_version}_linux_${arch}.zip" "${scratch}/terraform.zip" \
  && echo "${digest}  ${scratch}/terraform.zip" | sha256sum --check --status \
  && mkdir -p "${HOME}/.local/bin" \
  && python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extract("terraform", sys.argv[2])' "${scratch}/terraform.zip" "${HOME}/.local/bin" \
  && chmod 0755 "${HOME}/.local/bin/terraform"; then
  say "${step}" "installed, ${terraform_version}, digest matches"
  command -v terraform >/dev/null 2>&1 || say "${step}" "note: ${HOME}/.local/bin is not on PATH"
else
  problem "${step}" "FAILED: download, digest check or unpack of ${terraform_version}"
fi

# --- 5. Frontend packages, on request ----------------------------------------
if [[ "${frontend}" -eq 1 ]]; then
  for directory in frontend frontend/landing; do
    step="npm ci (${directory})"
    if [[ -d "${ROOT}/${directory}/node_modules" ]]; then
      say "${step}" "ok, node_modules is there"
    elif [[ "${check_only}" -eq 1 ]]; then
      problem "${step}" "missing"
    elif (cd "${ROOT}/${directory}" && npm ci --no-audit --no-fund >"${scratch}/npm.log" 2>&1); then
      say "${step}" "installed from the lockfile"
    else
      problem "${step}" "FAILED: $(tail -1 "${scratch}/npm.log")"
    fi
  done
fi

# SECONDS is bash's own count since the script started. It is printed because
# this runs at every session start, and a start-up cost nobody sees is one
# nobody trims.
if [[ "${problems}" -eq 0 ]]; then
  say "result" "ready in ${SECONDS}s"
  exit 0
fi
say "result" "${problems} step(s) need attention after ${SECONDS}s; the gates that use them will say SKIP or fail"
[[ "${session_start}" -eq 1 ]] && exit 0
exit 1
