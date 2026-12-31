#!/usr/bin/env bash
# .claude/hooks/session-start.sh — rebuild the owner's session tooling inside
# a Claude Code cloud container, at the exact versions the owner approved.
#
# Why this file exists
# --------------------
# Cloud session containers are recreated. Only the repository clone and the
# base image survive a restart: on 2026-10-16 ~/.claude/settings.json,
# ~/.claude/skills and ~/.local/bin were all gone afterwards. Without this
# hook every new session starts without graphify, which the owner approved on
# 2026-10-16, and either spends its first minutes reinstalling it by hand or
# works without it. The harness runs a SessionStart hook from the repository's
# .claude/settings.json at session start and caches the container state once
# the hook completes, so the cost is paid once per container rather than once
# per session.
#
# Two plugins this script used to install are taken out instead
# -------------------------------------------------------------
# Until 2026-12-29 it also installed caveman (JuliusBrussee/caveman) and
# claude-mem (thedotmack/claude-mem). The owner removed both that day.
# Deleting the install steps alone would not have removed them: a container
# cached before then holds both plugins enabled, and starts every session with
# them. So steps 1 and 2 uninstall each one where it is found and do nothing
# where it is not. claude-mem's saved notes, $HOME/.claude-mem, are left where
# they are: this script never deletes what a person might want back.
#
# What is approved, and how this script holds to it
# -------------------------------------------------
# graphify's hook-guard runs before every Bash, Grep, Read and Glob call, as
# the session user, in every session. A floating install would let an upstream
# push — a compromise or just a breaking change — into every fresh container
# with nobody reviewing it. So it is pinned to what the owner approved, and a
# mismatch stops this script rather than printing a note:
#
#   graphifyy   0.9.92 from PyPI with its "terraform" extra (the HCL parser,
#               without which no .tf, .hcl or .tfvars file reaches the
#               graph), its whole 31-package closure held to
#               graphify-constraints.txt beside this file and to packages
#               uploaded before GRAPHIFY_EXCLUDE_NEWER
#
# What each step writes, and where (everything under $HOME except step 6's
# graphify-out/, which .gitignore keeps out of the repository), and what it
# fetches over the network
# ------------------------------------------------------------------------
#   1. claude plugin uninstall caveman@caveman, and its marketplace
#   2. claude plugin uninstall claude-mem@thedotmack, and its marketplace
#        -> $HOME/.claude/settings.json (enabledPlugins and
#           extraKnownMarketplaces) and $HOME/.claude/plugins, only where the
#           plugin or its marketplace is still there. Fetches nothing.
#   3. uv tool install "graphifyy[terraform]==<pin>" -c graphify-constraints.txt
#      --exclude-newer <date>, unless the pinned version is installed and its
#      closure already matches the constraints file
#        -> $HOME/.local/bin/graphify and $HOME/.local/bin/graphify-mcp, with
#           the environment under $HOME/.local/share/uv/tools/graphifyy
#           (pypi.org and files.pythonhosted.org). The installed closure is
#           compared with the constraints file afterwards.
#   4. graphify install            (run from $HOME — see below)
#        -> $HOME/.claude/skills/graphify/SKILL.md and a "# graphify" section
#           appended to $HOME/.claude/CLAUDE.md
#   5. graphify's two PreToolUse hooks ("hook-guard search" on Bash|Grep,
#      "hook-guard read" on Read|Glob) belong to the repository since
#      2026-12-31: .claude/settings.json registers them for every clone, and
#      CLAUDE.md carries graphify's rules. Until then this step ran `graphify
#      claude install` from $HOME to put them in $HOME/.claude/settings.json.
#      A container cached before then still holds that copy, which would run
#      each guard twice per call, so this step takes it out.
#        -> $HOME/.claude/settings.json, only where a graphify hook-guard
#           hook is still there. Fetches nothing.
#   6. .claude/hooks/graphify-refresh.py
#        -> graphify-out/ in the repository, rebuilt in a detached background
#           process by `graphify update .` (tree-sitter only: no LLM, no API
#           cost), and only when the checkout moved since the last rebuild.
#           The script's docstring says why it is a Claude Code hook and not
#           graphify's git hooks. Fetches nothing.
#
# Why graphify's installer runs from $HOME
# ----------------------------------------
# `graphify install` writes the skill and its CLAUDE.md section under
# $HOME/.claude. graphify's other installers write into the current directory's
# .claude/settings.json and CLAUDE.md, and run from $HOME, a later version that
# did the same could not reach the committed .claude/settings.json and
# CLAUDE.md — protected paths that only a person's review may change, and the
# file this very hook is registered in. The repository's own graphify
# configuration is committed, not installed. The last check this script makes
# proves the repository's settings file and its CLAUDE.md are byte-identical to
# what they were before the first step ran.
#
# Time and budget. On 2026-10-17 a fresh run, which then also installed the two
# plugins, took 28 s on a fast proxy and 3 min 52 s on a slow one, of which
# 3 min 33 s was uv downloading graphify's closure. The hook's timeout in
# .claude/settings.json is 900 s. A run the harness kills leaves nothing
# half-done that the next run does not redo: every step checks its own marker
# before acting.
#
# Non-interactive and fail-closed. Every claude invocation reads stdin from
# /dev/null and no -y is passed, so the CLI refuses anything that would need a
# person's answer, and the failure here names the step.
#
# Idempotent. Every step checks its own marker before doing anything, so a
# start on a cached container costs a few list commands and nothing else.

set -euo pipefail

# Local developers keep their own setup; only a cloud session runs this.
if [ "${CLAUDE_CODE_REMOTE:-}" != "true" ]; then
  exit 0
fi

: "${HOME:?HOME must be set}"

# --- The approved artefacts --------------------------------------------------

readonly GRAPHIFY_PIN="0.9.92"
# graphifyy 0.9.92 was uploaded to PyPI at 2026-10-16T17:57:56Z. Nothing
# uploaded after this instant is a candidate for any package in the closure.
readonly GRAPHIFY_EXCLUDE_NEWER="2026-10-17T00:00:00Z"

# --- The plugins the owner removed on 2026-12-29 -----------------------------

readonly CAVEMAN_MARKETPLACE="caveman"
readonly CAVEMAN_PLUGIN="caveman@caveman"
readonly CLAUDE_MEM_MARKETPLACE="thedotmack"
readonly CLAUDE_MEM_PLUGIN="claude-mem@thedotmack"

# uv and graphify live in $HOME/.local/bin, and a fresh container's PATH is not
# guaranteed to carry it yet.
case ":${PATH}:" in
  *":${HOME}/.local/bin:"*) ;;
  *) export PATH="${HOME}/.local/bin:${PATH}" ;;
esac

# The repository root: what the harness passes, else derived from this file's
# own location, so a hand run from any directory finds the same file.
repo_dir="${CLAUDE_PROJECT_DIR:-}"
if [ -z "$repo_dir" ]; then
  repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fi
readonly repo_dir
readonly repo_settings="${repo_dir}/.claude/settings.json"
readonly repo_claude_md="${repo_dir}/CLAUDE.md"
readonly graphify_constraints="${repo_dir}/.claude/hooks/graphify-constraints.txt"
readonly config_dir="${HOME}/.claude"
readonly user_settings="${config_dir}/settings.json"
readonly user_claude_md="${config_dir}/CLAUDE.md"
readonly graphify_skill="${config_dir}/skills/graphify/SKILL.md"
readonly log="${config_dir}/session-start.log"

mkdir -p "$config_dir"
: >"$log"

# Failure reporting. `step` names what is running; `fail` reports a failure
# this script diagnosed itself, and the EXIT trap reports any other non-zero
# exit under `set -e` so that no failure leaves without naming its step. An
# ERR trap would fire twice for a failure inside a subshell or a command
# substitution, which is why EXIT is used instead.
step="startup"
reported=0
fail() {
  reported=1
  echo "session setup FAILED at ${step}: $* (log: ${log})" >&2
  exit 1
}
on_exit() {
  local code=$?
  if [ "$code" -ne 0 ] && [ "$reported" -eq 0 ]; then
    echo "session setup FAILED at ${step}: exit status ${code} (log: ${log})" >&2
  fi
}
trap on_exit EXIT

say() { echo "session-start: ${step}: $*"; }

# Tool output goes to the log rather than into the session's context, and
# stdin is closed so nothing can wait on a prompt.
run() { "$@" >>"$log" 2>&1 </dev/null; }

fingerprint() { # $1 = file; "absent" when there is none
  if [ -f "$1" ]; then
    sha256sum "$1" | cut -d' ' -f1
  else
    echo "absent"
  fi
}

for tool in claude jq sha256sum; do
  command -v "$tool" >/dev/null 2>&1 || fail "'${tool}' is not on PATH"
done

# graphify's installers and the plugin CLI both resolve the user's Claude
# directory from $HOME; a CLAUDE_CONFIG_DIR pointing elsewhere would split the
# writes between two trees, so it is refused rather than guessed around.
if [ -n "${CLAUDE_CONFIG_DIR:-}" ] && [ "${CLAUDE_CONFIG_DIR%/}" != "$config_dir" ]; then
  fail "CLAUDE_CONFIG_DIR is '${CLAUDE_CONFIG_DIR}', not '${config_dir}'; this script only knows the default layout"
fi

[ -f "$graphify_constraints" ] || fail "${graphify_constraints} is missing, so graphify's closure cannot be held"

settings_before="$(fingerprint "$repo_settings")"
claude_md_before="$(fingerprint "$repo_claude_md")"
removed_this_run=0

# --- Marker probes ----------------------------------------------------------

marketplace_present() { # $1 = marketplace name as `claude plugin marketplace list` reports it
  claude plugin marketplace list --json </dev/null 2>>"$log" \
    | jq -e --arg name "$1" 'any(.[]; .name == $name)' >/dev/null
}

# The CLI keeps two records of a marketplace — the declaration in the user
# settings and ~/.claude/plugins/known_marketplaces.json — and lists nothing
# when they disagree, while still refusing to add over the declaration. A
# declared-but-unlisted marketplace is that half-written state.
marketplace_declared() { # $1 = marketplace name
  [ -f "$user_settings" ] && jq -e --arg name "$1" '
    (.extraKnownMarketplaces // {}) | has($name)
  ' "$user_settings" >/dev/null 2>>"$log"
}

plugin_present() { # $1 = plugin id, e.g. caveman@caveman
  claude plugin list --json </dev/null 2>>"$log" \
    | jq -e --arg id "$1" 'any(.[]; .id == $id)' >/dev/null
}

graphify_version() { graphify --version 2>/dev/null | awk '{print $2}'; }

# The interpreter of graphify's own environment, for reading what it ships
# and what it resolved. Never run from a directory the installer wrote.
graphify_python() {
  local bin
  bin="$(readlink -f "$(command -v graphify)")" || return 1
  printf '%s/python' "$(dirname "$bin")"
}

graphify_skill_present() {
  [ -f "$graphify_skill" ] && [ -f "$user_claude_md" ] && grep -q '^# graphify' "$user_claude_md"
}

# Either of graphify's guards in the user settings: the copy that step 5 takes
# out now that the repository registers them.
user_hooks_present() {
  [ -f "$user_settings" ] && jq -e '
    any(.hooks.PreToolUse // [] | .[] | .hooks[]? | .command // "";
        test("graphify hook-guard (search|read)( |$)"))
  ' "$user_settings" >/dev/null 2>>"$log"
}

# The installed closure, sorted as the constraints file is compared below.
installed_closure() {
  local python_bin
  python_bin="$(graphify_python)" || return 1
  uv pip freeze --python "$python_bin" 2>>"$log" | sort
}

# --- Steps ------------------------------------------------------------------

# Take a plugin and the marketplace that served it out, and prove both are
# gone. The plugin goes first and with --keep-data, because `marketplace
# remove` on its own cascades to the plugins it served and deletes their saved
# data "where it can".
ensure_removed() { # $1 = marketplace name, $2 = plugin id served from it
  local found=0
  if plugin_present "$2"; then
    found=1
    run claude plugin uninstall "$2" --keep-data --json
    plugin_present "$2" && fail "plugin '$2' is still installed after uninstall"
  fi
  if marketplace_present "$1" || marketplace_declared "$1"; then
    found=1
    run claude plugin marketplace remove "$1" --json
    marketplace_present "$1" && fail "marketplace '$1' is still listed after remove"
    marketplace_declared "$1" && fail "marketplace '$1' is still declared in ${user_settings} after remove"
  fi
  if [ "$found" -eq 0 ]; then
    say "skipped, plugin '$2' and marketplace '$1' are not here"
  else
    removed_this_run=1
    say "done, removed plugin '$2' and marketplace '$1'"
  fi
}

step="step 1 (remove ${CAVEMAN_PLUGIN})"
ensure_removed "$CAVEMAN_MARKETPLACE" "$CAVEMAN_PLUGIN"

step="step 2 (remove ${CLAUDE_MEM_PLUGIN})"
ensure_removed "$CLAUDE_MEM_MARKETPLACE" "$CLAUDE_MEM_PLUGIN"

step="step 3 (graphify ${GRAPHIFY_PIN} with its terraform extra)"
# What uv resolved must be exactly what the constraints file names: a package
# the file does not mention, or at another version, is a closure nobody
# reviewed. The comparison ignores the file's comments and blank lines. The
# version alone is not enough to skip the install: a container cached before
# 2026-12-31 holds 0.9.92 without the HCL parser.
expected="$(grep -v -E '^\s*(#|$)' "$graphify_constraints" | tr -d ' ' | sort)"
if command -v graphify >/dev/null 2>&1 && [ "$(graphify_version)" = "$GRAPHIFY_PIN" ] \
  && [ "$(installed_closure)" = "$expected" ]; then
  say "skipped, graphify ${GRAPHIFY_PIN} already installed with the approved closure"
else
  command -v uv >/dev/null 2>&1 || fail "'uv' is not on PATH, so graphify cannot be installed"
  if command -v graphify >/dev/null 2>&1; then
    say "graphify $(graphify_version) is present but not as approved (version or closure); installing the pin"
  fi
  run uv tool install "graphifyy[terraform]==${GRAPHIFY_PIN}" \
    --constraints "$graphify_constraints" \
    --exclude-newer "$GRAPHIFY_EXCLUDE_NEWER"
  command -v graphify >/dev/null 2>&1 || fail "graphify is not on PATH after install"
  [ "$(graphify_version)" = "$GRAPHIFY_PIN" ] || fail "graphify reports $(graphify_version) after installing ${GRAPHIFY_PIN}"
  say "done, installed graphify ${GRAPHIFY_PIN} with its terraform extra"
fi
python_bin="$(graphify_python)" || fail "cannot locate graphify's own interpreter"
resolved="$(installed_closure)"
if [ "$resolved" != "$expected" ]; then
  {
    echo "resolved closure:"; echo "$resolved"
    echo "constraints file:"; echo "$expected"
  } >>"$log"
  fail "graphify's installed closure differs from ${graphify_constraints} (both are listed in the log)"
fi
say "ok, graphify's $(printf '%s\n' "$expected" | wc -l | tr -d ' ')-package closure matches the constraints file"

step="step 4 (graphify skill and user CLAUDE.md section)"
if graphify_skill_present; then
  say "skipped, ${graphify_skill} and the graphify section of ${user_claude_md} exist"
else
  (cd "$HOME" && run graphify install)
  graphify_skill_present || fail "${graphify_skill} or the graphify section of ${user_claude_md} is missing after install"
  say "done, wrote ${graphify_skill} and the graphify section of ${user_claude_md}"
fi

step="step 5 (graphify hook-guard hooks: the repository's, not the user's)"
if user_hooks_present; then
  # Only graphify's guard commands go; any other hook in the same group stays,
  # and a group left with no hooks goes with them. Written back through the
  # same file, so its mode and owner are kept.
  rewritten="$(jq '
    .hooks.PreToolUse |= (
      map(.hooks |= map(select((.command // "") | test("graphify hook-guard (search|read)( |$)") | not)))
      | map(select((.hooks | length) > 0))
    )
  ' "$user_settings" 2>>"$log")" || fail "could not rewrite ${user_settings} without the graphify hooks"
  printf '%s\n' "$rewritten" >"$user_settings"
  user_hooks_present && fail "a graphify hook-guard hook is still in ${user_settings} after removal"
  say "done, removed the graphify hook-guard hooks from ${user_settings}; .claude/settings.json registers them"
else
  say "skipped, no graphify hook-guard hook in ${user_settings}"
fi

step="step 6 (graph refresh)"
# Detaches at once: the rebuild, when one is due, runs in its own session and
# writes graphify-out/claude-refresh.log, so session start never waits for it.
run env CLAUDE_PROJECT_DIR="$repo_dir" "$python_bin" -I "${repo_dir}/.claude/hooks/graphify-refresh.py"
say "done, graphify-out/ rebuilds in the background if the checkout moved since its last build"

step="final check (repository files untouched)"
settings_after="$(fingerprint "$repo_settings")"
claude_md_after="$(fingerprint "$repo_claude_md")"
if [ "$settings_before" != "$settings_after" ]; then
  fail "${repo_settings} changed while this script ran (sha256 ${settings_before} -> ${settings_after}); either a step wrote into the repository or another process edited it meanwhile — re-run once before blaming the hook"
fi
if [ "$claude_md_before" != "$claude_md_after" ]; then
  fail "${repo_claude_md} changed while this script ran (sha256 ${claude_md_before} -> ${claude_md_after}); either a step wrote into the repository or another process edited it meanwhile — re-run once before blaming the hook"
fi
say "ok, ${repo_settings} and ${repo_claude_md} unchanged (sha256 ${settings_after}, ${claude_md_after})"

if [ "$removed_this_run" -ne 0 ]; then
  echo "session-start: note, a plugin was removed in this run; it is gone after /reload-plugins or the next session start"
fi
echo "session setup complete"
