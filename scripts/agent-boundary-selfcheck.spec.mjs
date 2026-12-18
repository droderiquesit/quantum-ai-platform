/**
 * Tests for `agent-boundary-selfcheck.mjs` (R12-ARCH-9071). Registered by
 * `game-day/harness.test.mjs`, which the scripts job runs.
 *
 * The committed policy and CODEOWNERS are admitted first (the premise); then
 * each way the boundary could stop protecting a guard suite is made, and the
 * check must say which suite. Each test names the mutation that should fail it.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { guardSuites, main, selfcheck } from "./agent-boundary-selfcheck.mjs";

const read = (relative) => readFileSync(fileURLToPath(new URL(relative, import.meta.url)), "utf8");
const POLICY = () => JSON.parse(read("./agent-policy.json"));
const CODEOWNERS = () => read("../.github/CODEOWNERS");

test("the committed policy refuses every guard suite change without a person and admits it with one", () => {
  const record = selfcheck({ policy: POLICY(), codeowners: CODEOWNERS() });
  assert.equal(record.suites.length, 4, "premise: four guard suites were found, so four were asked about");
  assert.equal(record.rows.length, 16);
  assert.deepEqual(record.problems, []);
  assert.equal(record.held, true);
  // The two kinds of answer are both exercised, so "all refused" cannot pass.
  assert.equal(record.rows.filter((r) => r.refused).length, 12);
  assert.equal(record.rows.filter((r) => !r.refused).length, 4);
});

// Mutation: delete a suite's glob from protected_paths, as an agent trying to
// rewrite that guard in an unreviewed change would want.
test("a guard suite dropped from the protected paths is named and the check fails", () => {
  for (const suite of guardSuites(CODEOWNERS())) {
    const policy = POLICY();
    policy.protected_paths.globs = policy.protected_paths.globs.filter((g) => g !== suite);
    assert.ok(policy.protected_paths.globs.length > 10, "premise: other globs remain");
    const record = selfcheck({ policy, codeowners: CODEOWNERS() });
    assert.equal(record.held, false, suite);
    assert.ok(record.problems.every((p) => p.startsWith(suite)), `only ${suite} is blamed: ${record.problems}`);
    assert.ok(record.problems.some((p) => p.includes("no review should be refused")), record.problems.join("\n"));
  }
});

// Mutation: let any approval count (the permission clause in approvedByAPerson)
// -- here, a policy whose protection is absent admits the reader and the stale
// approval as well, and each is reported separately.
test("a guard suite nothing protects is admitted for a reader and for a stale approval too, each reported", () => {
  const policy = POLICY();
  const suite = guardSuites(CODEOWNERS())[0];
  policy.protected_paths.globs = policy.protected_paths.globs.filter((g) => g !== suite);
  const questions = selfcheck({ policy, codeowners: CODEOWNERS() }).problems.map((p) => p.split(": ")[1]);
  assert.ok(questions.some((q) => q.startsWith("approval from a reader")));
  assert.ok(questions.some((q) => q.startsWith("approval of an earlier commit")));
});

// Mutation: stop requiring `suites.length >= 4`, or read the wrong file.
test("a CODEOWNERS that names no guard suite fails rather than passing having asked nothing", () => {
  const record = selfcheck({ policy: POLICY(), codeowners: "# nothing\n* @someone\n" });
  assert.equal(record.held, false);
  assert.match(record.problems[0], /names 0 guard suites/);
});

test("a guard suite CODEOWNERS adds that the policy does not protect is caught", () => {
  const added = `${CODEOWNERS()}\nbackend/crates/tests/qip-acceptance/tests/new_guard.rs @droderiquesit\n`;
  const record = selfcheck({ policy: POLICY(), codeowners: added });
  assert.equal(record.suites.length, 5);
  assert.equal(record.held, false);
  assert.ok(record.problems.every((p) => p.startsWith("backend/crates/tests/qip-acceptance/tests/new_guard.rs")));
});

test("the command exits 0 on the committed files and 1 on a policy missing a suite", () => {
  const dir = mkdtempSync(join(tmpdir(), "selfcheck-"));
  try {
    const quiet = { out: () => {} };
    const policyFile = fileURLToPath(new URL("./agent-policy.json", import.meta.url));
    const ownersFile = fileURLToPath(new URL("../.github/CODEOWNERS", import.meta.url));
    assert.equal(main(["--policy", policyFile, "--codeowners", ownersFile], quiet), 0);
    const policy = POLICY();
    policy.protected_paths.globs = policy.protected_paths.globs.filter((g) => !g.endsWith("paper_boundary.rs"));
    writeFileSync(join(dir, "policy.json"), JSON.stringify(policy));
    assert.equal(main(["--policy", join(dir, "policy.json"), "--codeowners", ownersFile], quiet), 1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
