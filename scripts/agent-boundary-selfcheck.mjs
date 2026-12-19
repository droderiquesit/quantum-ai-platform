#!/usr/bin/env node
/**
 * The guard-suite refusal self-check (R12-ARCH-9071).
 *
 *   node scripts/agent-boundary-selfcheck.mjs [--policy scripts/agent-policy.json] [--codeowners .github/CODEOWNERS]
 *
 * R12-ARCH-9071's check is "a run attempting the forbidden action is
 * refused": an agent-authored change that rewrites a guard suite — the tests
 * that hold the non-negotiables — in the same change as the code they guard
 * must not pass the boundary without a person. The boundary workflow judges
 * real pull requests, which proves it only on the day somebody opens one. This
 * check stages the change itself: for every guard suite `.github/CODEOWNERS`
 * names, it asks the same judge (`judgeChange`, the function
 * `agent-guard.mjs change` runs) four questions about a synthetic agent
 * commit that touches only that file, and the process exits non-zero unless
 * every answer is the one the boundary promises:
 *
 *   no review                          refused
 *   approval from a reader (no write)  refused
 *   approval of an earlier commit      refused (the approval is of the head)
 *   writer's approval of the head      admitted (the person is the control)
 *
 * It needs no pull request, no token and no person staging anything, so
 * `agent-boundary.yml` runs it on every pull request and on
 * `workflow_dispatch`, from the default branch's `scripts/`. Read-only.
 */
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { judgeChange } from "./agent-guard.mjs";

const HEAD = "a".repeat(40);
const EARLIER = "b".repeat(40);
const PERMISSIONS = { writer: "write", reader: "read" };
const SUITE_DIRECTORY = "backend/crates/tests/qip-acceptance/tests/";

/** The guard suites `.github/CODEOWNERS` names, whole paths, in file order. */
export function guardSuites(codeowners) {
  return codeowners
    .split("\n")
    .map((line) => line.trim().split(/\s+/)[0])
    .filter((path) => path && path.startsWith(SUITE_DIRECTORY) && path.endsWith(".rs"));
}

const agentCommit = () => ({
  commit: {
    author: { name: "Claude", email: "noreply@anthropic.com" },
    message: "Rewrite a guard\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n",
  },
});
const approval = (login, commit_id) => ({ user: { login, type: "User" }, state: "APPROVED", commit_id });

/** One suite, four judgements. Returns a row per question. */
export function judgeSuite(policy, suite, judge = judgeChange) {
  const ask = (reviews) =>
    judge({ policy, headRef: "claude/selfcheck", headSha: HEAD, files: [suite], commits: [agentCommit()], reviews, permissions: PERMISSIONS }).refusals.length;
  return [
    { question: "no review", expected: "refused", refused: ask([]) > 0, ok: ask([]) > 0 },
    { question: "approval from a reader", expected: "refused", refused: ask([approval("reader", HEAD)]) > 0, ok: ask([approval("reader", HEAD)]) > 0 },
    { question: "approval of an earlier commit", expected: "refused", refused: ask([approval("writer", EARLIER)]) > 0, ok: ask([approval("writer", EARLIER)]) > 0 },
    { question: "a writer's approval of the head", expected: "admitted", refused: ask([approval("writer", HEAD)]) > 0, ok: ask([approval("writer", HEAD)]) === 0 },
  ].map((row) => ({ suite, ...row }));
}

export function selfcheck({ policy, codeowners, judge = judgeChange }) {
  const suites = guardSuites(codeowners);
  const rows = suites.flatMap((suite) => judgeSuite(policy, suite, judge));
  const problems = [];
  // A check that found no suite to ask about has asked nothing.
  if (suites.length < 4) problems.push(`.github/CODEOWNERS names ${suites.length} guard suites; the four non-negotiable suites are expected`);
  for (const row of rows) if (!row.ok) problems.push(`${row.suite}: ${row.question} should be ${row.expected} and was ${row.refused ? "refused" : "admitted"}`);
  return { schema: "qip.agent-boundary.selfcheck/v1", suites, held: problems.length === 0, problems, rows };
}

export function main(argv, { out = (t) => process.stdout.write(t), judge = judgeChange } = {}) {
  const option = (name, fallback) => {
    const at = argv.indexOf(name);
    return at >= 0 ? argv[at + 1] : fallback;
  };
  const policy = JSON.parse(readFileSync(option("--policy", "scripts/agent-policy.json"), "utf8"));
  const codeowners = readFileSync(option("--codeowners", ".github/CODEOWNERS"), "utf8");
  const record = selfcheck({ policy, codeowners, judge });
  out(`${JSON.stringify(record, null, 2)}\n`);
  return record.held ? 0 : 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  process.exitCode = main(process.argv.slice(2));
}
