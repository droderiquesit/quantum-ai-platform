#!/usr/bin/env bash
# Run the gates a change touches, and print one evidence line for each.
#
# Why this file exists
# --------------------
# `make check` is the gate, and it is the wrong first move in a session. It
# runs the whole workspace suite for a one-line documentation fix, and it
# prints tens of thousands of lines that a model then reads and pays for. The
# two shortcuts people reach for instead are both worse: running nothing, or
# piping the output through `tail`, which keeps the last lines whether or not
# they are the ones that matter. A committed build log half a megabyte long
# sat under `.claude/` until 2026-12-30 for exactly this reason.
#
# So this script picks the gates from the diff, sends every byte of output to
# a log file, and prints for each gate the line a report has to quote: the
# passed and failed counts, the warning count, the scanner's verdict. A
# failure prints the failing tests and the first errors, not the whole log.
#
# What it is not
# --------------
# It is not `make check` and it is not CI. `quick` runs a changed crate's own
# tests, not the crates that depend on it, and every gate it leaves out is
# printed as SKIP with the reason. `.claude/rules/00-enterprise-governance.md`
# says a check that did not run is reported as not run; the SKIP lines are
# that report. Run `full`, or `make check`, before a pull request.
#
# Usage
#   ./scripts/validate.sh            # quick: the gates the diff touches
#   ./scripts/validate.sh full       # every gate, the whole workspace
#   ./scripts/validate.sh --list     # what quick would run, and run nothing
#   BASE_REF=origin/main LOGS=/dir   # where the diff starts, where logs go
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly ROOT
cd "${ROOT}" || exit 1

mode="quick"
list_only=0
for argument in "$@"; do
  case "${argument}" in
    quick | full) mode="${argument}" ;;
    --list) list_only=1 ;;
    -h | --help) sed -n '2,31p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "validate: unknown argument '${argument}' (quick, full, --list)" >&2; exit 2 ;;
  esac
done

LOGS="${LOGS:-${TMPDIR:-/tmp}/qip-validate}"
readonly LOGS
mkdir -p "${LOGS}" || exit 1

passed=0
failed=0
skipped=0

report() { printf '%-4s %-11s %s\n' "$1" "$2" "$3"; }
skip() { skipped=$((skipped + 1)); report SKIP "$1" "$2"; }

# The diff: committed since the base, uncommitted, and untracked. Without a
# base there is no honest notion of "what changed", so quick refuses to guess
# and says to run full.
base_ref="${BASE_REF:-origin/main}"
# A cloud session clones the one branch it was started on. Main's commits are
# then usually present and only its name is missing, so ask the remote for
# the name once. On 2026-12-30 a fresh session got "no merge base" here, in
# the one place this script was written for.
if [[ "${base_ref}" == origin/* ]] && ! git rev-parse --verify --quiet "${base_ref}^{commit}" >/dev/null; then
  git fetch --quiet origin "${base_ref#origin/}:refs/remotes/${base_ref}" 2>/dev/null || true
fi
base="$(git merge-base HEAD "${base_ref}" 2>/dev/null || true)"
if [[ -z "${base}" && "${mode}" == "quick" ]]; then
  echo "validate: no merge base with ${base_ref} (a shallow clone cut before the branch point?): run 'git fetch --deepen=200 origin' or 'full'" >&2
  exit 2
fi
changed="$({
  [[ -n "${base}" ]] && git diff --name-only "${base}" HEAD
  git diff --name-only HEAD
  git ls-files --others --exclude-standard
} | sort -u)"

touches() { grep -qE "$1" <<<"${changed}"; }

# Changed crates, by package name. The directory is not the name for every
# crate, so the name comes from the crate's own manifest.
crates=()
while IFS= read -r manifest; do
  [[ -f "${manifest}" ]] || continue
  name="$(sed -n 's/^name *= *"\(.*\)"/\1/p' "${manifest}" | head -1)"
  [[ -n "${name}" ]] && crates+=("${name}")
done < <(sed -n 's#^\(backend/crates/[^/]*/[^/]*\)/.*#\1/Cargo.toml#p' <<<"${changed}" | sort -u)

# Acceptance suites, chosen by what each suite reads. A suite is run when its
# source names a changed file in full, or names one of that file's directories
# as a directory: `.claude/agents"` or `docs/blueprint/`, but not
# `.claude/rules/domains/core-rust.md`, which names one rule and not the
# directory. Without that distinction, and without skipping comment lines, a
# rule change selected 25 of the suites on 2026-12-30. A table of suites per
# directory would be shorter and would be wrong within a month: this
# repository has corrected a hand-kept list of its own suites three times.
suites=()
suite_dir="backend/crates/tests/qip-acceptance/tests"
if [[ "${mode}" == "quick" ]]; then
  patterns="$(grep -vE '^backend/crates/' <<<"${changed}" | awk -F/ '
    function esc(s) { gsub(/[][\\.^$*+?(){}|]/, "\\\\&", s); return s }
    NF {
      print "(^|[^/A-Za-z0-9._-])" esc($0)
      dir = $1
      if (NF > 1) print "\"" esc(dir) "/?\""
      for (i = 2; i < NF; i++) {
        dir = dir "/" $i
        print esc(dir) "(/?[^/A-Za-z0-9._-]|/\\{|$)"
      }
    }' | sort -u)"
  while IFS= read -r suite; do
    [[ -n "${suite}" ]] && suites+=("$(basename "${suite}" .rs)")
  done < <({
    # Code lines only. A comment that cites a rule does not read it, and most
    # suites here cite the rule they were written to hold.
    if [[ -n "${patterns}" ]]; then
      for suite in "${suite_dir}"/*.rs; do
        # Not a pipe: under pipefail, `grep -q` leaving at its first match
        # kills the writer, and a large suite then counts as no match.
        grep -qE -f <(printf '%s\n' "${patterns}") <(grep -vE '^[[:space:]]*//' "${suite}") && echo "${suite}"
      done
    fi
    sed -n "s#^\(${suite_dir}/[^/]*\.rs\)\$#\1#p" <<<"${changed}"
    # The one named exception. `documentation` checks every link in every
    # document by walking docs/, so no directory name in its source says it
    # reads the page that changed.
    grep -qE '\.md$' <<<"${changed}" && echo "${suite_dir}/documentation.rs"
  } | sort -u)
fi

# One gate: run it, keep the log, print the evidence line. `evidence` is a
# function that reads the log and prints the line; the verdict is the
# command's exit status and never whether the parse found anything.
gate() {
  local name="$1" evidence="$2"
  shift 2
  local log="${LOGS}/${name}.log"
  if [[ "${list_only}" -eq 1 ]]; then
    report RUN "${name}" "$*"
    return 0
  fi
  if "$@" >"${log}" 2>&1 && "${evidence}" "${log}" check; then
    passed=$((passed + 1))
    report PASS "${name}" "$("${evidence}" "${log}")"
  else
    failed=$((failed + 1))
    report FAIL "${name}" "$("${evidence}" "${log}")  (log: ${log})"
    { grep -E '^test .* \.\.\. FAILED$' "${log}" | sort -u | head -20
      grep -E '^(error|warning)(\[|:)' "${log}" | sort | uniq -c | sort -rn | head -10
      grep -qE '^(test .* FAILED|error|warning)' "${log}" || tail -15 "${log}"
    } | sed 's/^/       /'
  fi
}

# Both columns, as scripts/count-tests.sh counts them: a failing binary prints
# `test result: FAILED.` and would vanish from a sum of the `ok` lines.
tests_line() {
  [[ "${2:-}" == "check" ]] && return 0
  local ok bad binaries
  ok="$(grep -oE 'test result: [A-Za-z]+\. [0-9]+ passed' "$1" | awk '{s+=$(NF-1)} END {print s+0}')"
  bad="$(grep -oE 'test result: [A-Za-z]+\. [0-9]+ passed; [0-9]+ failed' "$1" | awk '{s+=$(NF-1)} END {print s+0}')"
  binaries="$(grep -c '^test result:' "$1")"
  echo "${ok} passed, ${bad} failed in ${binaries} test binaries"
}
# CI builds with RUSTFLAGS="-D warnings", so a warning there is a failure.
# This counts them instead of setting the flag, because changing RUSTFLAGS
# between two invocations rebuilds the whole target directory.
warnings_line() {
  local count
  count="$(grep -cE '^warning(\[|:)' "$1")"
  [[ "${2:-}" == "check" ]] && { [[ "${count}" -eq 0 ]]; return; }
  echo "${count} warnings, $(grep -cE '^error(\[|:)' "$1") errors"
}
# A tool that is silent when it is satisfied leaves an empty log, and an empty
# evidence line reads as a gate that printed nothing because it did not run.
last_line() {
  [[ "${2:-}" == "check" ]] && return 0
  local line
  line="$(grep -v '^[[:space:]]*$' "$1" | tail -1 | cut -c1-160)"
  echo "${line:-exit 0, no output}"
}
node_line() {
  [[ "${2:-}" == "check" ]] && return 0
  echo "$(sed -n 's/^# pass //p' "$1" | tail -1) passed, $(sed -n 's/^# fail //p' "$1" | tail -1) failed"
}

in_backend() { (cd backend && "$@"); }
package_flags() { printf -- '-p\n%s\n' "$@"; }

# --- Rust -------------------------------------------------------------------
if [[ "${mode}" == "full" ]]; then
  gate fmt last_line in_backend cargo fmt --all --check
  gate clippy warnings_line in_backend cargo clippy --workspace --all-targets --all-features
  gate test tests_line in_backend cargo test --workspace --all-features --no-fail-fast
else
  if touches '^backend/.*\.rs$'; then
    gate fmt last_line in_backend cargo fmt --all --check
  else
    skip fmt "no Rust file changed"
  fi
  if touches '^backend/(Cargo\.(toml|lock)|rust-toolchain\.toml)$'; then
    gate clippy warnings_line in_backend cargo clippy --workspace --all-targets --all-features
    skip test "the workspace manifest changed: every crate is affected, run 'full'"
  elif [[ "${#crates[@]}" -gt 0 ]]; then
    mapfile -t flags < <(package_flags "${crates[@]}")
    gate clippy warnings_line in_backend cargo clippy "${flags[@]}" --all-targets --all-features
    mapfile -t own < <(printf '%s\n' "${crates[@]}" | grep -vx 'qip-acceptance')
    if [[ "${#own[@]}" -gt 0 ]]; then
      mapfile -t flags < <(package_flags "${own[@]}")
      gate test tests_line in_backend cargo test "${flags[@]}" --all-features --no-fail-fast
      report NOTE test "ran ${own[*]} only; crates that depend on them were not run"
    fi
  else
    skip clippy "no crate changed"
    skip test "no crate changed"
  fi
  if [[ "${#suites[@]}" -gt 0 ]]; then
    mapfile -t flags < <(printf -- '--test\n%s\n' "${suites[@]}")
    gate acceptance tests_line in_backend cargo test -p qip-acceptance "${flags[@]}" --no-fail-fast
    report NOTE acceptance "${#suites[@]} suite(s) that read the changed paths: ${suites[*]}"
  else
    skip acceptance "no acceptance suite reads a changed path"
  fi
fi

# --- Policy scans -----------------------------------------------------------
if [[ "${mode}" == "full" ]] || touches '(^|/)Cargo\.(toml|lock)$|^scripts/dependency-allowlist\.txt$'; then
  gate deps last_line ./scripts/check-dependencies.sh
else
  skip deps "no manifest, lockfile or allow-list change"
fi
gate secrets last_line ./scripts/check-secrets.sh

if [[ "${mode}" == "full" ]] || touches '^\.claude/(hooks/|settings\.json$)'; then
  gate hooks last_line python3 .claude/hooks/test_hooks.py
else
  skip hooks "no hook or settings change"
fi

# --- Scripts ----------------------------------------------------------------
mapfile -t shells < <(grep -E '\.sh$' <<<"${changed}" | while IFS= read -r f; do [[ -f "${f}" ]] && echo "${f}"; done)
if [[ "${#shells[@]}" -gt 0 ]]; then
  if command -v shellcheck >/dev/null 2>&1; then
    gate shell last_line bash -c 'shellcheck "$@" && echo "$# script(s) clean under shellcheck"' _ "${shells[@]}"
  else
    skip shell "shellcheck is not installed; CI's trunk job runs it"
  fi
else
  skip shell "no shell script changed"
fi

# A script test runs when the script beside it changed, or when its own code
# reads a changed path, by the rule the suites above are chosen with.
# scripts/agent-guard.test.mjs reads every agent file and every pending
# release patch; on 2026-12-30 it was the test that refused an agent file
# with no row in the policy, and this gate had skipped it because no .mjs
# file had changed. `full` runs every one, by the same patterns as
# `./eng verify job scripts`, which is what CI runs.
mapfile -t node_tests < <({
  if [[ "${mode}" == "full" ]]; then
    git ls-files 'scripts/*.test.mjs' 'scripts/*.spec.mjs' 'scripts/**/*.test.mjs' 'scripts/**/*.spec.mjs'
  else
    grep -E '^scripts/.*\.mjs$' <<<"${changed}" | sed -E 's/\.(test|spec)\.mjs$/.mjs/' \
      | while IFS= read -r f; do
          for t in "${f%.mjs}.test.mjs" "${f%.mjs}.spec.mjs"; do [[ -f "${t}" ]] && echo "${t}"; done
        done
    if [[ -n "${patterns:-}" ]]; then
      while IFS= read -r t; do
        grep -qE -f <(printf '%s\n' "${patterns}") <(grep -vE '^[[:space:]]*(//|/?\*)' "${t}") && echo "${t}"
      done < <(git ls-files 'scripts/*.test.mjs' 'scripts/**/*.test.mjs')
    fi
  fi
} | sort -u)
if [[ "${#node_tests[@]}" -gt 0 ]]; then
  if command -v node >/dev/null 2>&1; then
    gate node node_line node --test "${node_tests[@]}"
  else
    skip node "node is not installed; CI's scripts job runs these"
  fi
else
  skip node "no script test reads a changed path"
fi

# --- Infrastructure and frontend --------------------------------------------
if [[ "${mode}" == "full" ]] || touches '^infrastructure/.*\.(tf|tfvars)$'; then
  if command -v terraform >/dev/null 2>&1; then
    gate terraform last_line bash -c 'terraform -chdir=infrastructure/terraform fmt -check -recursive && echo "terraform fmt: no diff"'
    report NOTE terraform "fmt only; 'make infra' also validates, and needs provider downloads"
  else
    skip terraform "terraform is not installed: ./scripts/bootstrap-cloud.sh installs the pinned one"
  fi
else
  skip terraform "no Terraform file changed"
fi

if touches '^frontend/'; then
  if [[ -d frontend/node_modules ]]; then
    gate frontend last_line bash -c 'cd frontend && npm run lint --workspace portal'
    report NOTE frontend "lint only; CI also builds both applications"
  else
    skip frontend "frontend/node_modules is absent: ./scripts/bootstrap-cloud.sh --frontend"
  fi
else
  skip frontend "no frontend file changed"
fi

# --- What the pull request will need ----------------------------------------
# `a changed rule is cited` is a required check and reads the PR body, so it
# cannot pass or fail here. What can be said here is which files it will ask
# about, from the same list the check uses.
if command -v node >/dev/null 2>&1 && [[ -n "${changed}" ]]; then
  # shellcheck disable=SC2016  # the quoted text is JavaScript, not shell
  rules="$(printf '%s\n' "${changed}" | node --input-type=module -e '
    import { isRule } from "./scripts/rule-citation.mjs";
    import { readFileSync } from "node:fs";
    const files = readFileSync(0, "utf8").split("\n").filter((f) => f && isRule(f));
    if (files.length) console.log(files.map((f) => "`" + f + "`").join(", "));
  ' 2>/dev/null || true)"
  [[ -n "${rules}" ]] && report NOTE rules "the PR body needs  **Rule changed:** ${rules}"
fi
if [[ -x scripts/handoff.sh ]]; then
  handoff="$(scripts/handoff.sh path 2>/dev/null || true)"
  [[ -n "${handoff}" && -f "${handoff}" ]] \
    && report NOTE handoff "${handoff} exists: clear it before the merge (scripts/handoff.sh clear)"
fi

[[ "${list_only}" -eq 1 ]] && exit 0
echo "validate ${mode}: ${passed} passed, ${failed} failed, ${skipped} skipped — logs in ${LOGS}"
[[ "${failed}" -eq 0 ]]
