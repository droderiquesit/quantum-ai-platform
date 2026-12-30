#!/usr/bin/env bash
# Report what Claude Code sessions on this machine consumed, read from the
# transcripts on disk.
#
# Why this file exists
# --------------------
# "This saves tokens" is a claim, and this repository does not accept a claim
# without a measurement. The measurement already exists: every session writes
# its usage to ~/.claude/projects/**/*.jsonl. ccusage adds those lines up. It
# reads local files only and is run on demand; nothing here runs per session.
#
# How it is held
# --------------
#   - one exact version, below. npm checks the download against the registry's
#     integrity value for that version; this script holds no digest of its own.
#   - CCUSAGE_TELEMETRY_DISABLED and DO_NOT_TRACK are set, because upstream
#     documents telemetry as on by default.
#   - --offline, so it uses its bundled price table and makes no price request.
#
# Read the token columns. The cost column is list price from a bundled table:
# on a subscription it is not a bill, and a model the table does not know is
# priced at zero. Cache reads dominate a long session, which is why the first
# thing to shrink is what loads into every turn.
#
# Usage
#   scripts/session-usage.sh                  totals, one screen
#   scripts/session-usage.sh --since 20261201 the same, from a date
#   scripts/session-usage.sh raw daily        ccusage's own table (daily,
#                                             session, monthly, blocks, ...)
set -euo pipefail

readonly CCUSAGE_VERSION="20.1.7"

if ! command -v npx >/dev/null 2>&1; then
  echo "session-usage: npx is not installed; this needs Node" >&2
  exit 1
fi
export CCUSAGE_TELEMETRY_DISABLED=1 DO_NOT_TRACK=1

if [[ "${1:-}" == "raw" ]]; then
  shift
  exec npx -y "ccusage@${CCUSAGE_VERSION}" "${1:-daily}" --offline "${@:2}"
fi

# shellcheck disable=SC2016  # the quoted text is JavaScript, not shell
npx -y "ccusage@${CCUSAGE_VERSION}" daily --offline --json "$@" | node -e '
let text = "";
process.stdin.on("data", (chunk) => (text += chunk)).on("end", () => {
  const data = JSON.parse(text);
  const totals = data.totals || {};
  const days = Object.values(data).find(Array.isArray) || [];
  const n = (value) => (value || 0).toLocaleString("en-US").padStart(15);
  const total = totals.totalTokens || 0;
  const share = total ? ((100 * (totals.cacheReadTokens || 0)) / total).toFixed(1) : "0.0";
  console.log(`days with activity ${String(days.length).padStart(15)}`);
  console.log(`input tokens       ${n(totals.inputTokens)}`);
  console.log(`output tokens      ${n(totals.outputTokens)}`);
  console.log(`cache write tokens ${n(totals.cacheCreationTokens)}`);
  console.log(`cache read tokens  ${n(totals.cacheReadTokens)}   (${share}% of the total)`);
  console.log(`total tokens       ${n(total)}`);
  const unpriced = (totals.unpricedModels || []).length;
  console.log(`list-price estimate, not a bill: $${(totals.totalCost || 0).toFixed(2)}` +
    (unpriced ? `; ${unpriced} model(s) had no price and count as zero` : ""));
});
'
