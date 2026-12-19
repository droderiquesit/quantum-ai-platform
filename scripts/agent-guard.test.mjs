/**
 * The agent boundary's tests: `node --test scripts/agent-guard.test.mjs`.
 *
 * Each names the mutation of `agent-guard.mjs` or `agent-policy.json` that
 * should make it fail. Commits and reviews are in the shape GitHub's REST
 * API returns them, because that is what the workflow hands the script.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gatherRange, ghApi, globToRegExp, isAgentCommit, judgeChange, judgeDispatch, judgeRange, judgeSandboxWorkflow, loadLanes, main, matchesAny, pathsOf } from "./agent-guard.mjs";

const POLICY = JSON.parse(readFileSync(new URL("./agent-policy.json", import.meta.url), "utf8"));
const HEAD = "a".repeat(40);

const agentCommit = (role) => ({
  commit: {
    author: { name: "Claude", email: "noreply@anthropic.com" },
    message: `Do a thing\n\nCo-Authored-By: Claude <noreply@anthropic.com>${role ? `\nAgent-Role: ${role}` : ""}\n`,
  },
});
const personCommit = { commit: { author: { name: "Dana", email: "dana@example.invalid" }, message: "Do a thing by hand\n" } };
// What the workflow reads from GitHub for each reviewer.
const PERMS = { dana: "write", erin: "admin", rita: "read" };
const approval = (login, commit_id = HEAD, type = "User") => ({ user: { login, type }, state: "APPROVED", commit_id });

test("globs cross directories only where they say so", () => {
  assert.ok(globToRegExp(".github/**").test(".github/workflows/deploy.yml"));
  assert.ok(globToRegExp("**/CLAUDE.md").test("CLAUDE.md"));
  assert.ok(globToRegExp("**/CLAUDE.md").test("infrastructure/CLAUDE.md"));
  assert.ok(globToRegExp("scripts/check-*.sh").test("scripts/check-secrets.sh"));
  assert.ok(!globToRegExp("scripts/check-*.sh").test("scripts/fleet/check-x.sh"));
  assert.ok(!globToRegExp("frontend/**").test("frontendx/a.ts"));
});

// Mutation: drop the co-author marker; a commit whose author is the user
// but whose trailer names the agent must still be recognised.
test("an agent commit is recognised by its co-author trailer alone", () => {
  const borrowed = {
    commit: { author: { name: "Dana", email: "dana@example.invalid" }, message: "x\n\nCo-Authored-By: Claude Opus <noreply@anthropic.com>\n" },
  };
  assert.ok(isAgentCommit(borrowed, POLICY.agent_markers));
  assert.ok(!isAgentCommit(personCommit, POLICY.agent_markers));
});

// GOV-9067. Mutation: give chief-orchestrator a may_edit list, or skip the
// role check.
test("a planner role cannot land code", () => {
  const { agent, refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "claude/plan", headSha: HEAD,
    files: ["backend/crates/runtime/qip-kernel/src/cycle.rs"],
    commits: [agentCommit("chief-orchestrator")], reviews: [approval("dana")],
  });
  assert.ok(agent);
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /chief-orchestrator role \(planner\) may not change/);
});

// The admitting half of the role check: a coder inside its own paths, with
// nothing protected, needs nobody. Mutation: refuse every agent change.
test("a coder inside its own paths is admitted without a review", () => {
  const { agent, refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
    files: ["frontend/portal/src/app/page.tsx"], commits: [agentCommit("frontend-engineer")], reviews: [],
  });
  assert.ok(agent);
  assert.deepEqual(refusals, []);
});

test("a coder outside its own paths is refused", () => {
  const { refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
    files: ["frontend/portal/src/app/page.tsx", "infrastructure/terraform/main.tf"],
    commits: [agentCommit("frontend-engineer")], reviews: [],
  });
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /infrastructure\/terraform\/main\.tf/);
});

test("an undeclared role is refused rather than ignored", () => {
  const { refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
    files: ["docs/x.md"], commits: [agentCommit("root")], reviews: [],
  });
  assert.match(refusals[0], /does not define/);
});

// Protected paths. Mutation: drop `.github/**` from protected_paths, or the
// approval check.
test("an agent change to a workflow needs a person's approval of the head commit", () => {
  const base = {
    policy: POLICY, permissions: PERMS, headRef: "claude/ci", headSha: HEAD,
    files: [".github/workflows/deploy.yml"], commits: [agentCommit("cloud-platform-engineer")],
  };
  // Premise: the role admits the path, so only the protection can refuse.
  assert.ok(matchesAny(".github/workflows/deploy.yml", POLICY.roles["cloud-platform-engineer"].may_edit));

  assert.equal(judgeChange({ ...base, reviews: [] }).refusals.length, 1, "no review");
  assert.equal(judgeChange({ ...base, reviews: [approval("dana", "b".repeat(40))] }).refusals.length, 1, "approval of an older commit");
  assert.equal(judgeChange({ ...base, reviews: [approval("claude-reviewer")] }).refusals.length, 1, "approval by an agent");
  assert.equal(judgeChange({ ...base, reviews: [approval("helper[bot]", HEAD, "Bot")] }).refusals.length, 1, "approval by a bot");
  assert.deepEqual(judgeChange({ ...base, reviews: [approval("dana")] }).refusals, [], "a person approved the head");
  const withdrawn = [approval("dana"), { user: { login: "dana", type: "User" }, state: "CHANGES_REQUESTED", commit_id: HEAD }];
  assert.equal(judgeChange({ ...base, reviews: withdrawn }).refusals.length, 1, "approval later withdrawn");
  const commented = [approval("dana"), { user: { login: "dana", type: "User" }, state: "COMMENTED", commit_id: HEAD }];
  assert.deepEqual(judgeChange({ ...base, reviews: commented }).refusals, [], "a later comment does not withdraw");
});

// The paper boundary's Terraform layer is protected even inside the cloud
// engineer's own territory. Mutation: drop it from protected_paths.
test("the autonomy ceiling's validation file is protected", () => {
  const { refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
    files: ["infrastructure/terraform/variables.tf"], commits: [agentCommit("cloud-platform-engineer")], reviews: [],
  });
  assert.equal(refusals.length, 1);
});

// R12-ARCH-9071. The suites that hold the non-negotiables are protected, so an
// agent cannot weaken a guard in the same unreviewed change as the code it
// guards. Every guard suite CODEOWNERS singles out must be here too, so the two
// lists cannot drift. Mutation: drop paper_boundary.rs from protected_paths.
test("an agent change to a guard suite needs a person's approval", () => {
  const owners = readFileSync(new URL("../.github/CODEOWNERS", import.meta.url), "utf8");
  const suites = owners.split("\n")
    .map((l) => l.trim().split(/\s+/)[0])
    .filter((p) => p && p.startsWith("backend/crates/tests/qip-acceptance/tests/") && p.endsWith(".rs"));
  // Premise: CODEOWNERS names the guard suites, so the loop below runs.
  assert.ok(suites.includes("backend/crates/tests/qip-acceptance/tests/paper_boundary.rs"), suites.join(","));
  assert.ok(suites.includes("backend/crates/tests/qip-acceptance/tests/architecture.rs"), suites.join(","));
  for (const suite of suites) {
    // Premise: the test engineer's role admits the file, so only protection refuses it.
    assert.ok(matchesAny(suite, POLICY.roles["test-engineer"].may_edit), suite);
    const { refusals } = judgeChange({
      policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
      files: [suite], commits: [agentCommit("test-engineer")], reviews: [],
    });
    assert.equal(refusals.length, 1, suite);
  }
});

// ADR 0124 §1. A new decision record and the index row that lists it are the
// agent's to write without a person: each records a decision, and a gate
// reads them only to hold their form. Mutation: delete
// self_reviewable_protected_paths from the policy, or drop the status check
// in isSelfReviewable.
test("an agent's new decision record and its index row pass the boundary unreviewed", () => {
  const files = ["docs/adr/0124-an-example.md", "docs/adr/README.md"];
  // Premise: both are protected, so only the exemption admits them.
  for (const f of files) assert.ok(matchesAny(f, POLICY.protected_paths.globs), f);
  const base = { policy: POLICY, permissions: PERMS, headRef: "claude/notes", headSha: HEAD, files, commits: [agentCommit()], reviews: [] };
  const statuses = new Map([["docs/adr/0124-an-example.md", "added"], ["docs/adr/README.md", "modified"]]);
  assert.deepEqual(judgeChange({ ...base, statuses }).refusals, []);
  // The same record edited rather than added is an accepted decision rewritten: a person decides.
  const edited = new Map([["docs/adr/0124-an-example.md", "modified"], ["docs/adr/README.md", "modified"]]);
  const { refusals } = judgeChange({ ...base, statuses: edited });
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /docs\/adr\/0124-an-example\.md/);
  assert.doesNotMatch(refusals[0], /README\.md/, "the refusal names only the path that needs a person");
});

// The exemption is exactly two globs, and every protected glob still refuses
// an agent's change under every status. Mutation: add any protected path to
// either list, or widen a glob to "docs/adr/**" or ".claude/rules/**".
test("the self-reviewable set is pinned and every other protected glob still needs a person", () => {
  assert.deepEqual(POLICY.self_reviewable_protected_paths.globs, ["docs/adr/README.md"]);
  assert.deepEqual(POLICY.self_reviewable_protected_paths.added_only_globs, ["docs/adr/0*.md"]);
  // One concrete path per protected glob, derived from the glob itself, so a
  // glob added later is covered without anyone remembering to add a case.
  const example = (glob) => glob.replace(/\*\*/g, "x/y.txt").replace(/\*/g, "x");
  for (const glob of POLICY.protected_paths.globs) {
    const f = example(glob);
    assert.ok(matchesAny(f, [glob]), `${f} is an example of ${glob}`);
    for (const status of ["added", "modified", "removed", "renamed"]) {
      const { refusals } = judgeChange({
        policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
        files: [f, "docs/adr/README.md"], commits: [agentCommit()], reviews: [],
        statuses: new Map([[f, status], ["docs/adr/README.md", "modified"]]),
      });
      assert.equal(refusals.length, 1, `${f} ${status}`);
      assert.ok(refusals[0].includes(f), `${f} is named`);
    }
  }
  // And the rules that bind agents, by name, since a derived example need
  // not land on them: a top-level file, an architecture rule, a domain note.
  for (const f of [".claude/rules/01-security-and-safety.md", ".claude/rules/architecture/00-boundaries.md", ".claude/rules/domains/risk-and-execution.md", "CLAUDE.md"]) {
    const { refusals } = judgeChange({
      policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
      files: [f], commits: [agentCommit()], reviews: [], statuses: new Map([[f, "modified"]]),
    });
    assert.equal(refusals.length, 1, f);
  }
});

// A removed index, a renamed or copied record, and a record whose status is
// unknown all fall to the rule that needs a person. Mutation: exempt the
// index under every status, or treat `renamed` as `added`.
test("the index removed, a record renamed or copied, and a path with no status still need a person", () => {
  const judge = (files, statuses) => judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
    files, commits: [agentCommit()], reviews: [], statuses,
  }).refusals;
  assert.equal(judge(["docs/adr/README.md"], new Map([["docs/adr/README.md", "removed"]])).length, 1, "index removed");
  assert.equal(judge(["docs/adr/0124-an-example.md"], new Map([["docs/adr/0124-an-example.md", "renamed"]])).length, 1, "record renamed");
  assert.equal(judge(["docs/adr/0124-an-example.md"], new Map([["docs/adr/0124-an-example.md", "copied"]])).length, 1, "record copied");
  assert.equal(judge(["docs/adr/0124-an-example.md"], new Map()).length, 1, "no status");
  assert.equal(judge(["docs/adr/0124-an-example.md"], undefined).length, 1, "no statuses at all");
});

// A policy without the block is the policy before ADR 0124. Mutation:
// default the block when it is absent.
test("a policy with no self-reviewable block protects every protected path", () => {
  const { self_reviewable_protected_paths: _, ...older } = POLICY;
  const { refusals } = judgeChange({
    policy: older, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
    files: ["docs/adr/README.md"], commits: [agentCommit()], reviews: [], statuses: new Map([["docs/adr/README.md", "modified"]]),
  });
  assert.equal(refusals.length, 1);
});

// A rename names the path it left as well as the one it took, so a protected
// file cannot leave its rule by being moved under a self-reviewable name.
// The route was open before ADR 0124 (only `filename` was judged) and is
// closed with it. Mutation: drop `previous_filename` from pathsOf.
test("a protected file renamed into a decision record is judged on the path it left", () => {
  const moved = { filename: "docs/adr/0125-moved.md", status: "renamed", previous_filename: "infrastructure/terraform/variables.tf" };
  const { paths, status } = pathsOf(moved);
  assert.deepEqual(paths, ["docs/adr/0125-moved.md", "infrastructure/terraform/variables.tf"]);
  assert.equal(status, "renamed");
  assert.deepEqual(pathsOf("a/b.rs"), { paths: ["a/b.rs"], status: undefined });
  const { refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
    files: paths, commits: [agentCommit()], reviews: [], statuses: new Map([[moved.filename, status]]),
  });
  assert.equal(refusals.length, 1);
  assert.ok(refusals[0].includes("infrastructure/terraform/variables.tf"), "the path it left is named");
});

// ADR 0124 §1 on the deploy gate's range: an entry carries each file's
// status, and one gathered without the field exempts nothing. Mutation:
// default `statuses` to `added` for every file in judgeRange.
test("a range entry's statuses admit a new decision record and their absence does not", () => {
  const entry = { sha: "c".repeat(40), ...agentCommit(), files: ["docs/adr/0124-an-example.md"], pr: null };
  assert.deepEqual(judgeRange({ policy: POLICY, entries: [{ ...entry, statuses: { "docs/adr/0124-an-example.md": "added" } }] }).refusals, []);
  assert.equal(judgeRange({ policy: POLICY, entries: [{ ...entry, statuses: { "docs/adr/0124-an-example.md": "modified" } }] }).refusals.length, 1);
  assert.equal(judgeRange({ policy: POLICY, entries: [entry] }).refusals.length, 1);
});

// gatherRange carries the statuses and the renamed-from paths it read from
// GitHub, so the range gate judges what the pull-request gate judges.
// Mutation: map `files` to `filename` alone, or drop `statuses`.
test("gatherRange carries each file's status and the path a rename left", () => {
  const sha = "d".repeat(40);
  const base = "e".repeat(40);
  const api = (path) => {
    if (path.startsWith("repos/o/r/compare/")) return [{ total_commits: 1, commits: [{ sha, ...agentCommit() }] }];
    if (path === `repos/o/r/commits/${sha}`) {
      return [{ files: [
        { filename: "docs/adr/0125-moved.md", status: "renamed", previous_filename: "infrastructure/terraform/variables.tf" },
        { filename: "docs/adr/0126-new.md", status: "added" },
      ] }];
    }
    if (path === `repos/o/r/commits/${sha}/pulls`) return [];
    throw new Error(`unexpected ${path}`);
  };
  const [entry] = gatherRange({ api, repository: "o/r", base, head: sha });
  assert.deepEqual(entry.files, ["docs/adr/0125-moved.md", "infrastructure/terraform/variables.tf", "docs/adr/0126-new.md"]);
  assert.deepEqual(entry.statuses, { "docs/adr/0125-moved.md": "renamed", "docs/adr/0126-new.md": "added" });
  const { refusals } = judgeRange({ policy: POLICY, entries: [entry] });
  assert.equal(refusals.length, 1);
  assert.ok(refusals[0].includes("infrastructure/terraform/variables.tf"));
  assert.ok(!refusals[0].includes("0126-new.md"), "the added record is not what needs a person");
});

// Outside the protected paths a change with no marker is a person's, and
// needs nobody. Mutation: refuse every unmarked change.
test("an unmarked change outside the protected paths is outside the agent boundary", () => {
  const { agent, refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "fix/x", headSha: HEAD, files: ["backend/crates/runtime/qip-kernel/src/cycle.rs"], commits: [personCommit], reviews: [],
  });
  assert.equal(agent, false);
  assert.deepEqual(refusals, []);
});

const signed = (email) => ({
  commit: { ...personCommit.commit, committer: { name: "Dana", email }, verification: { verified: true, reason: "valid" } },
});

// GOV-9067. This test replaced "a person's own change is outside the agent
// boundary", which asserted that an unmarked, unsigned, unapproved change to
// deploy.yml was admitted — the exact shape an agent pushing as its user
// with no trailer takes. Mutation: return early for every unmarked change,
// as the guard did before.
test("an unmarked change to a protected path needs a person's signature or a person's approval", () => {
  const judge = (commits, reviews = []) =>
    judgeChange({ policy: POLICY, permissions: PERMS, headRef: "fix/x", headSha: HEAD, files: [".github/workflows/deploy.yml"], commits, reviews });

  const bare = judge([personCommit]);
  assert.equal(bare.agent, false);
  assert.equal(bare.refusals.length, 1);
  assert.match(bare.refusals[0], /no agent marker touches protected paths, 1 of its 1 commit\(s\) carry no person's verified signature/);

  // The admitting halves, each on its own.
  assert.deepEqual(judge([signed("dana@example.invalid")]).refusals, [], "signed by a person's key");
  assert.deepEqual(judge([personCommit], [approval("erin")]).refusals, [], "approved by a person");
});

// GitHub signs every API and web-editor commit itself, an agent's included.
// Mutation: empty web_flow_committer_emails, or read `verified` alone.
test("a commit signed by GitHub's web-flow key is not a person's signature", () => {
  const { refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "fix/x", headSha: HEAD, files: [".claude/settings.json"],
    commits: [signed("dana@example.invalid"), signed("noreply@github.com")], reviews: [],
  });
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /1 of its 2 commit\(s\) carry no person's verified signature/);
  // The merge button's own commit, web-flow signed, is not held against a
  // signed pull request. Mutation: drop the merge exemption.
  const merged = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "fix/x", headSha: HEAD, files: [".claude/settings.json"],
    commits: [signed("dana@example.invalid"), { ...signed("noreply@github.com"), parents: [{ sha: "c" }, { sha: "d" }] }], reviews: [],
  });
  assert.deepEqual(merged.refusals, []);
  // Nor is an approval of an earlier commit, the agent rule's own reading.
  const stale = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "fix/x", headSha: HEAD, files: [".claude/settings.json"],
    commits: [personCommit], reviews: [approval("erin", "b".repeat(40))],
  });
  assert.equal(stale.refusals.length, 1);
});

// A session that rewrites the author but commits as itself is still marked.
// Mutation: read the author fields only.
test("an agent committer is recognised even under a person's author name", () => {
  const disguised = {
    commit: { author: { name: "Dana", email: "dana@example.invalid" }, committer: { name: "Claude", email: "noreply@anthropic.com" }, message: "x\n" },
  };
  assert.ok(isAgentCommit(disguised, POLICY.agent_markers));
});

// A signature does not excuse an agent's protected change from approval.
// Mutation: let isPersonSigned stand in for approval on the agent branch.
test("an agent's protected change still needs approval even when signed", () => {
  const agentSigned = { commit: { ...agentCommit("technical-writer").commit, verification: { verified: true }, committer: { email: "dana@example.invalid" } } };
  const { agent, refusals } = judgeChange({
    policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD, files: [".claude/agents/technical-writer.md"], commits: [agentSigned], reviews: [],
  });
  assert.ok(agent);
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /no person has approved/);
});

// GOV-9067: no agent deploys. Mutation: empty the refused list.
test("an agent identity may not start a deploying workflow and a person may", () => {
  for (const workflow of ["deploy.yml", "infra.yml", "fleet.yml"]) {
    assert.ok(judgeDispatch({ policy: POLICY, actor: "claude-agent", workflow }), workflow);
    assert.ok(judgeDispatch({ policy: POLICY, actor: "release[bot]", workflow }), workflow);
    assert.equal(judgeDispatch({ policy: POLICY, actor: "dana", workflow }), undefined, workflow);
  }
  assert.equal(judgeDispatch({ policy: POLICY, actor: "claude-agent", workflow: "ci.yml" }), undefined);
});

// The policy's roles are the agents' own "Paths you may change", so neither
// can widen alone. Mutation: add a path to one side.
test("the policy's role table matches every agent definition", () => {
  const dir = new URL("../.claude/agents/", import.meta.url);
  const files = readdirSync(dir).filter((f) => f.endsWith(".md"));
  assert.ok(files.length >= 10, `found only ${files.length} agent definitions`);
  for (const file of files) {
    const role = file.replace(/\.md$/, "");
    const text = readFileSync(new URL(file, dir), "utf8");
    // The first non-empty line under the heading is the list; prose below
    // it names other files in backticks and is not part of the grant.
    const section = (text.split("## Paths you may change")[1] ?? "").split("\n").find((line) => line.trim() !== "") ?? "";
    const paths = [...section.matchAll(/`([^`]+)`/g)].map((m) => m[1]).filter((p) => !p.startsWith("#[") && (p.includes("/") || p.includes(".")));
    assert.ok(POLICY.roles[role], `${role} has no entry in agent-policy.json`);
    assert.deepEqual([...POLICY.roles[role].may_edit].sort(), paths.sort(), `${role}'s paths differ`);
  }
  assert.equal(Object.keys(POLICY.roles).length, files.length, "agent-policy.json defines a role no agent file has");
});

// SEC-9068, SEC-9084, CICD-9076: the workflow agent work runs in holds no
// secret, no cloud credential and no write. Mutation: let `secrets.` or
// `id-token: write` through.
test("a sandbox workflow with a secret, a credential, a write or no time limit is refused", () => {
  const clean = [
    "name: agent sandbox",
    "on:",
    "  workflow_dispatch:",
    "permissions:",
    "  contents: read",
    "jobs:",
    "  run:",
    "    runs-on: ubuntu-latest",
    "    timeout-minutes: 30",
    "    steps:",
    "      # secrets.NOTHING is mentioned only in this comment",
    "      - run: echo hi",
    "      - run: |",
    "          sudo iptables -A OUTPUT -m owner --gid-owner lane-egress -j REJECT",
    "          node agent-egress.mjs serve --port 3128",
    '          sudo setpriv --regid="$lane_gid" --no-new-privs -- true',
    "          node agent-egress.mjs verdict --log egress.jsonl",
    "",
  ].join("\n");
  assert.deepEqual(judgeSandboxWorkflow(clean), []);
  // Each variant must be refused for its own reason, not because it also
  // trips a neighbouring rule: `id-token: write` is also a write, and a
  // test that only counted problems passed with the OIDC rule deleted.
  const variants = [
    ["secret", clean.replace("echo hi", "echo ${{ secrets.TOKEN }}"), /secret/],
    ["oidc", clean.replace("    timeout-minutes: 30", "    timeout-minutes: 30\n    permissions:\n      id-token: write"), /OIDC/],
    ["environment", clean.replace("    timeout-minutes: 30", "    timeout-minutes: 30\n    environment: prod"), /environment/],
    ["write", clean.replace("  contents: read", "  contents: write"), /write permission/],
    ["untimed", clean.replace("    timeout-minutes: 30\n", ""), /no timeout-minutes/],
    ["target", clean.replace("  workflow_dispatch:", "  pull_request_target:"), /pull_request_target/],
  ];
  for (const [name, text, reason] of variants) {
    const problems = judgeSandboxWorkflow(text);
    assert.ok(problems.some((p) => reason.test(p)), `${name}: ${JSON.stringify(problems)}`);
  }
});

// SEC-9077: the lane's network is confined, and each piece of the
// confinement is required on its own, because each alone is the hole.
// Mutation: drop any one entry from `confinement` in judgeSandboxWorkflow.
test("a sandbox workflow that leaves the lane's network open in any one way is refused, for that reason", () => {
  const clean = [
    "permissions:",
    "  contents: read",
    "jobs:",
    "  run:",
    "    timeout-minutes: 30",
    "    steps:",
    "      - run: |",
    "          sudo iptables -A OUTPUT -m owner --gid-owner lane-egress -j REJECT",
    "          node agent-egress.mjs serve --port 3128",
    '          sudo setpriv --regid="$lane_gid" --no-new-privs -- true',
    "          node agent-egress.mjs verdict --log egress.jsonl",
    "",
  ].join("\n");
  assert.deepEqual(judgeSandboxWorkflow(clean), [], "premise: the confined fixture is admitted");
  const variants = [
    ["firewall", clean.replace(" -j REJECT", " -j ACCEPT"), /firewall/],
    ["privs", clean.replace(" --no-new-privs", ""), /no_new_privs/],
    ["group", clean.replace('--regid="$lane_gid"', "--regid=0"), /firewalled group/],
    ["proxy", clean.replace("agent-egress.mjs serve", "true"), /no egress proxy/],
    ["verdict", clean.replace("agent-egress.mjs verdict", "true"), /no egress verdict/],
    // A comment naming the pieces is not the pieces.
    ["comment", clean.replace("          node agent-egress.mjs verdict --log egress.jsonl", "          # agent-egress.mjs verdict"), /no egress verdict/],
  ];
  for (const [name, text, reason] of variants) {
    const problems = judgeSandboxWorkflow(text);
    assert.ok(problems.some((p) => reason.test(p)), `${name}: ${JSON.stringify(problems)}`);
  }
});

// The wiring half of GOV-9067: every workflow the policy refuses to agents
// actually calls the judge, naming itself, before its first credential.
// This one reads text — the behaviour is the `judgeDispatch` test above —
// and it exists so a workflow added to the list without the step, or a
// step naming the wrong file, fails here. Mutation: delete the guard from
// infra.yml, or name fleet.yml in image.yml's guard.
// The judge's command, as the shell runs it: comment lines dropped and
// backslash continuations joined, so a guard that survives only in a comment
// or in a disabled copy is not a guard (a reader on 2026-12-11 asked for this
// on R12-SEC-9068). Returns the --workflow name each dispatch call passes.
function dispatchJudgeCalls(text) {
  const code = text
    .split("\n")
    .filter((line) => !/^\s*#/.test(line))
    .join("\n")
    .replace(/\\\n\s*/g, " ");
  const calls = [];
  for (const line of code.split("\n")) {
    if (!/\bnode\s+\S*agent-guard\.mjs\s+dispatch\b/.test(line)) continue;
    const named = line.match(/--workflow\s+(\S+)/);
    calls.push(named ? named[1] : null);
  }
  return calls;
}

// Why the step holding a workflow's dispatch-judge call would not stop an
// agent, if it would not (R12-SEC-9068). A reader on 2026-12-11 neutered the
// guard without deleting it and every test passed: continue-on-error, a
// step-level if:, `|| true`, `if false; then`, no `set -euo pipefail`, or a
// constant actor in place of the two the run was started by. The Rust twin is
// guard_step_findings in qip-acceptance's release_step_patches.rs.
function guardStepFindings(text, workflow) {
  const lines = text.split("\n");
  const isCall = (line) => !/^\s*#/.test(line) && /\S*node\s+\S*agent-guard\.mjs\s+dispatch\b/.test(line);
  const calls = lines.flatMap((line, at) => (isCall(line) ? [at] : []));
  if (calls.length !== 1) return [`${workflow}: ${calls.length} dispatch-judge call(s), not exactly one`];
  const call = calls[0];
  const indent = (line) => line.length - line.trimStart().length;
  let start = call - 1;
  while (start >= 0 && !(lines[start].trimStart().startsWith("- ") && indent(lines[start]) < indent(lines[call]))) start--;
  if (start < 0) return [`${workflow}: the dispatch call is in no step`];
  const item = indent(lines[start]);
  let end = start + 1;
  while (end < lines.length && (lines[end].trim() === "" || indent(lines[end]) > item || /^\s*#/.test(lines[end]))) end++;
  const step = lines.slice(start, end);
  const code = step.map((line) => line.split("#")[0].trim().replace(/\s+/g, " "));
  const findings = [];
  if (code.some((l) => /^(- )?continue-on-error:/.test(l))) findings.push(`${workflow}: the guard step carries continue-on-error`);
  if (step.some((l) => (indent(l) === item + 2 && l.trimStart().startsWith("if:")) || (indent(l) === item && l.trimStart().startsWith("- if:")))) findings.push(`${workflow}: the guard step has a step-level if:`);
  let joined = "";
  for (const line of lines.slice(call, end)) {
    const trimmed = line.trim();
    if (trimmed.endsWith("\\")) joined += trimmed.slice(0, -1) + " ";
    else { joined += trimmed; break; }
  }
  if (!lines[call].trimStart().startsWith("node ")) findings.push(`${workflow}: the dispatch call is not a command of its own: ${joined}`);
  if (/\|\||;|&/.test(joined)) findings.push(`${workflow}: the dispatch call's failure is caught: ${joined}`);
  if (!joined.includes('--actor "$who"')) findings.push(`${workflow}: the dispatch call does not judge the loop's actor`);
  const before = code.slice(0, call - start);
  // The run block before the call holds exactly set -euo pipefail then the
  // loop header (a reader on the fourth pass): set +e, set +o, trap, alias or
  // a node() function before the call can disarm it.
  const run = before.indexOf("run: |");
  if (run < 0) findings.push(`${workflow}: the guard step has no run: | block`);
  else {
    const block = before.slice(run + 1).filter((l) => l !== "");
    if (JSON.stringify(block) !== JSON.stringify(["set -euo pipefail", 'for who in "$ACTOR" "$TRIGGERING_ACTOR"; do'])) findings.push(`${workflow}: the run block before the call is ${JSON.stringify(block)}`);
  }
  if (!before.includes("set -euo pipefail")) findings.push(`${workflow}: no set -euo pipefail before the call`);
  if (!before.includes('for who in "$ACTOR" "$TRIGGERING_ACTOR"; do')) findings.push(`${workflow}: the call is not inside a loop over both actors`);
  if (!code.includes("ACTOR: ${{ github.actor }}") || !code.includes("TRIGGERING_ACTOR: ${{ github.triggering_actor }}")) findings.push(`${workflow}: the step does not bind both actors`);
  // The loop holds the call and nothing else: nothing between `do` and the
  // call, and after its last continuation only `done`, then at most the
  // clean-up. No control flow anywhere in the step; no shell of its own.
  const header = 'for who in "$ACTOR" "$TRIGGERING_ACTOR"; do';
  const open = before.lastIndexOf(header);
  if (open >= 0 && before.slice(open + 1).some((l) => l !== "")) findings.push(`${workflow}: something runs between the loop's do and the dispatch call`);
  let last = call;
  while (last + 1 < end && lines[last].trimEnd().endsWith("\\")) last++;
  const after = code.slice(last + 1 - start).filter((l) => l !== "");
  const tail = JSON.stringify(after);
  if (tail !== JSON.stringify(["done"]) && tail !== JSON.stringify(["done", "rm -rf .agent-guard"])) findings.push(`${workflow}: after the dispatch call the step runs ${tail}`);
  for (const line of code) {
    const first = line.split(" ")[0];
    if (["exit", "break", "continue", "return", "if", "fi"].includes(first) || line.includes("&&")) findings.push(`${workflow}: control flow in the guard step: ${line}`);
  }
  if (step.some((l) => indent(l) === item + 2 && l.trimStart().startsWith("shell:"))) findings.push(`${workflow}: the guard step names its own shell`);
  // Default-deny on the step's shape: keys name, env and run only; env binds
  // only ACTOR and TRIGGERING_ACTOR; no defaults at workflow level or in the
  // guard's own job (defaults.run can change the shell or directory).
  let inEnv = false;
  for (const line of step) {
    const trimmed = line.trimStart();
    if (trimmed === "" || trimmed.startsWith("#")) continue;
    const at = indent(line);
    const key = trimmed.replace(/^- /, "").split(":")[0].trim();
    if (at === item || at === item + 2) {
      inEnv = key === "env";
      if (!["name", "env", "run"].includes(key)) findings.push(`${workflow}: the guard step carries the key ${key}`);
    } else if (inEnv && at === item + 4 && !["ACTOR", "TRIGGERING_ACTOR"].includes(key)) {
      findings.push(`${workflow}: the guard step's env binds ${key}`);
    }
  }
  const isDefaults = (line, at) => {
    const trimmed = line.split("#")[0].trimEnd();
    return indent(line) === at && (trimmed.trim() === "defaults:" || trimmed.trim().startsWith("defaults: "));
  };
  let job = start - 1;
  while (job >= 0 && !(indent(lines[job]) === 2 && lines[job].trimEnd().endsWith(":") && !lines[job].trimStart().startsWith("#"))) job--;
  let jobEnd = lines.length;
  if (job >= 0) {
    jobEnd = job + 1;
    while (jobEnd < lines.length && (lines[jobEnd].trim() === "" || indent(lines[jobEnd]) > 2 || lines[jobEnd].trimStart().startsWith("#"))) jobEnd++;
  }
  if (lines.some((l) => isDefaults(l, 0)) || (job >= 0 && lines.slice(job, jobEnd).some((l) => isDefaults(l, 4)))) findings.push(`${workflow}: the workflow or the guard's job sets defaults`);
  return findings;
}

// Decision 33.309(a), the twin of `pinned_job_findings` in
// qip-acceptance's release_step_patches.rs: the job that runs the dispatch
// judge is held byte-exact, normalised only for trailing whitespace, to
// scripts/agent-guard-pins/<workflow>.txt. A reader on the sixth pass broke
// each deny-list from outside the step (an env member at a deeper indent,
// `-   name:`, a job-level BASH_ENV, an earlier step writing GITHUB_ENV); a
// pinned job refuses every change, so the next shape needs no new rule.
function pinNormalised(text) {
  const lines = text.split("\n").map((line) => line.trimEnd());
  while (lines.length && (lines.at(-1).trim() === "" || lines.at(-1).trimStart().startsWith("#"))) lines.pop();
  return lines;
}

function pinnedJobFindings(text, workflow, canonical) {
  const lines = text.split("\n");
  const indent = (line) => line.length - line.trimStart().length;
  const significant = (line) => line.trim() !== "" && !line.trimStart().startsWith("#");
  const isCall = (line) => {
    const words = line.trim().split(/\s+/);
    return !line.trimStart().startsWith("#") && words.some((w, i) => w.endsWith("node") && (words[i + 1] ?? "").endsWith("agent-guard.mjs") && words[i + 2] === "dispatch");
  };
  const calls = lines.flatMap((line, i) => (isCall(line) ? [i] : []));
  if (calls.length !== 1) return [`${workflow}: ${calls.length} dispatch-judge call(s), not exactly one`];
  const [call] = calls;
  let start = -1;
  for (let i = call - 1; i >= 0; i--) if (significant(lines[i]) && indent(lines[i]) <= 2) { start = i; break; }
  if (start < 0) return [`${workflow}: the call is in no job`];
  if (indent(lines[start]) !== 2) return [`${workflow}: the call's job key is not at indent 2: ${lines[start]}`];
  let header = -1;
  for (let i = start - 1; i >= 0; i--) if (significant(lines[i]) && indent(lines[i]) === 0) { header = i; break; }
  if (header < 0 || lines[header].trimEnd() !== "jobs:") return [`${workflow}: the call's job is not under \`jobs:\``];
  const name = lines[start].trim().replace(/:$/, "");
  let end = lines.length;
  for (let i = call + 1; i < lines.length; i++) if (significant(lines[i]) && indent(lines[i]) <= 2) { end = i; break; }
  const findings = [];
  const sameName = lines.filter((l) => indent(l) === 2 && l.trimEnd().endsWith(":") && l.trim().replace(/:$/, "") === name).length;
  if (sameName !== 1) findings.push(`${workflow}: ${sameName} jobs are named \`${name}\``);
  const job = pinNormalised(lines.slice(start, end).join("\n"));
  const pinned = pinNormalised(canonical);
  if (job.join("\n") !== pinned.join("\n")) {
    let at = job.findIndex((line, i) => line !== pinned[i]);
    if (at < 0) at = Math.min(job.length, pinned.length);
    findings.push(`${workflow}: the guard's job \`${name}\` differs from scripts/agent-guard-pins/${workflow}.txt at its line ${at + 1}: found ${JSON.stringify(job[at])}, pinned ${JSON.stringify(pinned[at])}`);
  }
  return findings;
}

// Decision 33.309(b), as amended, the twin of `workflow_header_findings`:
// every column-0 key is one of these, once each, and the document starts at
// column 0. `defaults` is not here, so a workflow-level defaults: is refused
// in any form. A workflow-level env: must equal that workflow's own pinned
// header, scripts/agent-guard-pins/<workflow>.env.txt; a pin with no env:
// in the workflow is refused too. Other jobs' env and defaults are left
// alone: they reach only their own job.
const WORKFLOW_KEYS = ["name", "on", "permissions", "concurrency", "jobs", "env"];

function workflowHeaderFindings(text, workflow, envPin) {
  const lines = text.split("\n");
  const significant = (line) => line.trim() !== "" && !line.trimStart().startsWith("#");
  const indent = (line) => line.length - line.trimStart().length;
  const findings = [];
  const first = lines.find(significant);
  if (first !== undefined && indent(first) !== 0) findings.push(`${workflow}: the document does not start at column 0`);
  const top = lines.flatMap((line, i) => (significant(line) && indent(line) === 0 ? [i] : []));
  const key = (line) => line.split(":")[0].trimEnd();
  const keys = top.map((i) => key(lines[i]));
  keys.forEach((found, at) => {
    if (!WORKFLOW_KEYS.includes(found)) findings.push(`${workflow}: top-level key \`${found}\` is not one of ${WORKFLOW_KEYS}`);
    if (keys.slice(0, at).includes(found)) findings.push(`${workflow}: top-level key \`${found}\` appears twice`);
  });
  const env = keys.indexOf("env");
  if (env >= 0) {
    const end = top[env + 1] ?? lines.length;
    const block = pinNormalised(lines.slice(top[env], end).join("\n")).join("\n");
    if (envPin === undefined) findings.push(`${workflow}: a workflow-level env: with no pinned header at scripts/agent-guard-pins/${workflow}.env.txt`);
    else if (block !== pinNormalised(envPin).join("\n")) findings.push(`${workflow}: the workflow-level env: differs from scripts/agent-guard-pins/${workflow}.env.txt`);
  } else if (envPin !== undefined) {
    findings.push(`${workflow}: the pinned workflow-level env: is missing`);
  }
  return findings;
}

const pinnedHeader = (workflow) => {
  try {
    return readFileSync(new URL(`./agent-guard-pins/${workflow}.env.txt`, import.meta.url), "utf8");
  } catch {
    return undefined;
  }
};

const pinnedJob = (workflow) => readFileSync(new URL(`./agent-guard-pins/${workflow}.txt`, import.meta.url), "utf8");

// Decision 33.316, the twin of qip-acceptance's
// every_workflow_patch_in_the_release_sequence_keeps_the_pins_true: the
// release step's workflow patches, read from between the markers in
// docs/blueprint/lanes/wave1210-release-step.md, applied in order with
// `git apply` on a scratch copy, and after each one every workflow the
// policy then refuses to agents is held to its pins. Five patches judged
// ready once changed a pinned job and carried no pin hunk. Mutation: drop
// the pin hunk from any of them.
test("every workflow patch in the release sequence keeps the pins true", async () => {
  // Imported here, not at the top, so this test adds no line other release
  // patches read as context in this file.
  const { execFileSync } = await import("node:child_process");
  const { copyFileSync, existsSync, mkdirSync } = await import("node:fs");
  const { dirname } = await import("node:path");
  const root = new URL("../", import.meta.url).pathname;
  const doc = readFileSync(join(root, "docs/blueprint/lanes/wave1210-release-step.md"), "utf8");
  const start = doc.indexOf("<!-- workflow-sequence:start -->");
  const end = doc.indexOf("<!-- workflow-sequence:end -->");
  assert.ok(start >= 0 && end > start, "the release step lists its workflow sequence");
  const sequence = doc.slice(start, end).split("\n").slice(1).map((l) => l.trim()).filter(Boolean);
  assert.ok(sequence.length >= 10, `premise: the sequence lists the workflow patches, found ${sequence}`);
  const wanted = new Set(["scripts/agent-policy.json"]);
  for (const name of readdirSync(join(root, ".github/workflows"))) wanted.add(`.github/workflows/${name}`);
  for (const name of readdirSync(join(root, "scripts/agent-guard-pins"))) wanted.add(`scripts/agent-guard-pins/${name}`);
  for (const patch of sequence) {
    for (const match of readFileSync(join(root, patch), "utf8").matchAll(/^diff --git a\/(\S+) b\/(\S+)$/gm)) {
      wanted.add(match[1]);
      wanted.add(match[2]);
    }
  }
  const copy = () => {
    const into = mkdtempSync(join(tmpdir(), "pin-sequence-"));
    for (const file of wanted) {
      if (!existsSync(join(root, file))) continue;
      mkdirSync(dirname(join(into, file)), { recursive: true });
      copyFileSync(join(root, file), join(into, file));
    }
    execFileSync("git", ["init", "-q"], { cwd: into });
    // Patches that edit files the listed ones edit but change no workflow, so
    // are not on the list: a tree that holds one cannot reverse the listed
    // patch beneath it. Each is reversed first, only if the tree holds it.
    for (const companion of ["docs/blueprint/lanes/l6-cicd-9072-role-model-trailers-protected.patch"]) {
      if (!existsSync(join(root, companion))) continue;
      for (const file of readFileSync(join(root, companion), "utf8").matchAll(/^diff --git a\/(\S+) b\/\S+$/gm)) {
        if (existsSync(join(root, file[1])) && !existsSync(join(into, file[1]))) {
          mkdirSync(dirname(join(into, file[1])), { recursive: true });
          copyFileSync(join(root, file[1]), join(into, file[1]));
        }
      }
      try {
        execFileSync("git", ["apply", "-R", join(root, companion)], { cwd: into, stdio: "ignore" });
      } catch {
        // not held: the tree is below it
      }
    }
    // A landed tree carries the instant the owner wrote in the apply commit
    // (decision 33.320) where the lane-manifest patch wrote its placeholder;
    // put the placeholder back so that patch reverses.
    const policyFile = join(into, "scripts/agent-policy.json");
    if (existsSync(policyFile)) {
      const text = readFileSync(policyFile, "utf8");
      writeFileSync(policyFile, text.replace(/"trailer_required_after": "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z"/, '"trailer_required_after": "REPLACE-WITH-THE-INSTANT-OF-THE-APPLY-COMMIT"'));
    }
    return into;
  };
  const git = (cwd, args) => {
    try {
      execFileSync("git", args, { cwd, stdio: "ignore" });
      return true;
    } catch {
      return false;
    }
  };
  // The release step lands the list as a prefix, in order. Unwind the
  // longest prefix the tree already holds, last first, so a tree holding the
  // list can still be replayed: a later patch changes a file an earlier one
  // creates, and the earlier one no longer reverses alone.
  let dir;
  for (let landed = sequence.length; landed >= 0; landed--) {
    const candidate = copy();
    if (sequence.slice(0, landed).reverse().every((patch) => git(candidate, ["apply", "-R", join(root, patch)]))) {
      dir = candidate;
      break;
    }
    rmSync(candidate, { recursive: true, force: true });
  }
  try {
    for (const patch of sequence) {
      assert.ok(git(dir, ["apply", join(root, patch)]), `${patch} does not apply after the patches before it in the workflow sequence`);
      // Decision 33.320: the lane-manifest patch ships a placeholder for the
      // apply commit's instant, which the owner writes in the apply commit. It
      // must be there; it is replaced by a fixed past instant so the policy
      // reads as the applied one will.
      if (patch.endsWith("l6-cicd-9083-lane-manifest.patch")) {
        const policyFile = join(dir, "scripts/agent-policy.json");
        const text = readFileSync(policyFile, "utf8");
        assert.ok(text.includes('"trailer_required_after": "REPLACE-WITH-THE-INSTANT-OF-THE-APPLY-COMMIT"'), `${patch} no longer ships the instant's placeholder`);
        writeFileSync(policyFile, text.replace('"trailer_required_after": "REPLACE-WITH-THE-INSTANT-OF-THE-APPLY-COMMIT"', '"trailer_required_after": "2026-12-12T00:00:00Z"'));
      }
      const policy = JSON.parse(readFileSync(join(dir, "scripts/agent-policy.json"), "utf8"));
      for (const workflow of policy.dispatch_refused_for_agents.workflows) {
        const text = readFileSync(join(dir, ".github/workflows", workflow), "utf8");
        const pin = readFileSync(join(dir, "scripts/agent-guard-pins", `${workflow}.txt`), "utf8");
        const headerPath = join(dir, "scripts/agent-guard-pins", `${workflow}.env.txt`);
        const header = existsSync(headerPath) ? readFileSync(headerPath, "utf8") : undefined;
        const findings = [...pinnedJobFindings(text, workflow, pin), ...workflowHeaderFindings(text, workflow, header)];
        assert.deepEqual(findings, [], `after ${patch} the pins are not true`);
      }
    }
    // With the whole list applied, the committed-policy lane-trailer test
    // runs on the result. The round's manifest is generated at apply from the
    // history (decision 33.320), which this copy does not have, so a stand-in
    // with one orchestrator lane is written at the policy's path; whether the
    // generated one names every lane is agent-lanes.test.mjs's own test.
    const finalPolicy = JSON.parse(readFileSync(join(dir, "scripts/agent-policy.json"), "utf8"));
    if (finalPolicy.lane_manifest?.trailer_required_after) {
      const { cpSync } = await import("node:fs");
      cpSync(join(root, "scripts"), join(dir, "scripts.tree"), { recursive: true });
      for (const name of readdirSync(join(dir, "scripts.tree"))) {
        if (!existsSync(join(dir, "scripts", name))) cpSync(join(dir, "scripts.tree", name), join(dir, "scripts", name), { recursive: true });
      }
      const standIn = {
        comment: "A stand-in for the generated manifest, written by the workflow-sequence test.",
        lanes: [{ id: "orchestrator-platform", role: "cloud-platform-engineer", branch: "claude/integration", owns: ["scripts/agent-policy.json"], depends_on: [], acceptance: ["true"], budget: { minutes: 60, usd: 0, tokens: 0 } }],
      };
      if (!existsSync(join(dir, finalPolicy.lane_manifest.path))) writeFileSync(join(dir, finalPolicy.lane_manifest.path), JSON.stringify(standIn));
      // A child `node --test` that inherits NODE_TEST_CONTEXT reports to this
      // runner instead of printing, so the count below would read nothing.
      const childEnv = { ...process.env };
      delete childEnv.NODE_TEST_CONTEXT;
      let run;
      try {
        run = execFileSync("node", ["--test", "--test-name-pattern", "the committed policy turns the lane trailer on", "scripts/agent-guard.test.mjs"], { cwd: dir, encoding: "utf8", env: childEnv });
      } catch (error) {
        run = `${error.stdout ?? ""}${error.stderr ?? ""}`;
      }
      // node --test exits 0 when the pattern matches nothing, so count it.
      assert.match(run, /^# pass 1$/m, `the lane-trailer test did not run and pass on the applied list:\n${run.slice(-1500)}`);
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the pinned guard job refuses every change to the job", () => {
  const step = [
    "      - name: refuse an agent actor",
    "        env:",
    "          ACTOR: ${{ github.actor }}",
    "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}",
    "        run: |",
    "          set -euo pipefail",
    '          for who in "$ACTOR" "$TRIGGERING_ACTOR"; do',
    "            node .agent-guard/scripts/agent-guard.mjs dispatch \\",
    "              --policy .agent-guard/scripts/agent-policy.json \\",
    '              --actor "$who" --workflow x.yml',
    "          done",
  ].join("\n");
  const job = `  guard:\n    runs-on: ubuntu-latest\n    steps:\n      - name: check out\n        run: echo checkout\n${step}\n      - name: next\n        run: echo next`;
  const good = `name: x\non:\n  workflow_dispatch:\npermissions:\n  contents: read\nenv:\n  TARGET: dev\n  BUILD: dev\njobs:\n${job}\n\n  # the other job\n  other:\n    runs-on: ubuntu-latest\n    defaults:\n      run:\n        working-directory: backend\n    env:\n      OTHER: x\n    steps:\n      - run: echo other\n`;
  const header = "env:\n  TARGET: dev\n  BUILD: dev";
  const findings = (text) => [...guardStepFindings(text, "x.yml"), ...pinnedJobFindings(text, "x.yml", job), ...workflowHeaderFindings(text, "x.yml", header)];
  assert.deepEqual(findings(good), [], "premise: the fixture is admitted");
  assert.deepEqual(findings(good.replace("echo next", "echo next   ")), [], "premise: trailing whitespace is normalised");
  for (const [how, text] of [
    ["an env member at a deeper indent", good.replace("          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n", "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n            NODE_OPTIONS: --require /tmp/x.js\n")],
    ["`-   name:`", good.replace("      - name: refuse an agent actor", "      -   name: refuse an agent actor")],
    ["job-level BASH_ENV", good.replace("  guard:\n    runs-on: ubuntu-latest\n", "  guard:\n    runs-on: ubuntu-latest\n    env:\n      BASH_ENV: /tmp/x\n")],
    ["an earlier step writing GITHUB_ENV", good.replace("        run: echo checkout\n", '        run: echo "NODE_OPTIONS=--require /tmp/x.js" >> "$GITHUB_ENV"\n')],
    ["an earlier step writing GITHUB_PATH", good.replace("        run: echo checkout\n", '        run: echo /tmp/bin >> "$GITHUB_PATH"\n')],
    ["job-level defaults", good.replace("  guard:\n    runs-on: ubuntu-latest\n", '  guard:\n    runs-on: ubuntu-latest\n    defaults: { run: { shell: "bash {0}" } }\n')],
    ["a second job of the same name", `${good}  guard:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo\n`],
    ["the job moved to indent 4", good.replace("\n  guard:\n", "\n    guard:\n")],
    ["a step after the guard", good.replace("        run: echo next", "        run: echo next\n      - run: echo more")],
    ["workflow-level NODE_OPTIONS (a header key added)", good.replace("  BUILD: dev\n", "  BUILD: dev\n  NODE_OPTIONS: --require /tmp/x.js\n")],
    ["workflow-level BASH_ENV (a header key added)", good.replace("env:\n  TARGET: dev\n", "env:\n  BASH_ENV: /tmp/x\n  TARGET: dev\n")],
    ["a header key removed", good.replace("  BUILD: dev\n", "")],
    ["a header value changed", good.replace("  TARGET: dev\n", "  TARGET: prod\n")],
    ["the header as a flow map", good.replace("env:\n  TARGET: dev\n  BUILD: dev\n", "env: { TARGET: dev, BUILD: dev, NODE_OPTIONS: x }\n")],
    ["the header removed while pinned", good.replace("env:\n  TARGET: dev\n  BUILD: dev\n", "")],
    ["a second workflow-level env", good.replace("jobs:\n", "env:\n  NODE_OPTIONS: x\njobs:\n")],
    ["workflow defaults: block", good.replace("jobs:\n", "defaults:\n  run:\n    shell: bash {0}\njobs:\n")],
    ["workflow defaults: flow", good.replace("jobs:\n", "defaults: { run: { working-directory: /tmp } }\njobs:\n")],
    ["workflow defaults: quoted key", good.replace("jobs:\n", '"defaults":\n  run:\n    shell: bash {0}\njobs:\n')],
    ["the document indented", good.split("\n").map((l) => ` ${l}`).join("\n")],
  ]) {
    assert.notEqual(text, good, `premise: the ${how} fixture changed the workflow`);
    assert.ok(findings(text).length > 0, `a guard job changed by ${how} was admitted`);
  }
  // Each header term holds on its own, not only beside the step checker's
  // older column-0 defaults: rule (decision 33.309, amendment term 6).
  for (const [how, text] of [
    ["a header key added", good.replace("  BUILD: dev\n", "  BUILD: dev\n  NODE_OPTIONS: x\n")],
    ["a header key removed", good.replace("  BUILD: dev\n", "")],
    ["the header removed while pinned", good.replace("env:\n  TARGET: dev\n  BUILD: dev\n", "")],
    ["workflow defaults: block", good.replace("jobs:\n", "defaults:\n  run:\n    shell: bash {0}\njobs:\n")],
    ["workflow defaults: flow", good.replace("jobs:\n", "defaults: { run: { working-directory: /tmp } }\njobs:\n")],
  ]) {
    assert.notEqual(text, good, `premise: the ${how} fixture changed the workflow`);
    assert.ok(workflowHeaderFindings(text, "x.yml", header).length > 0, `the header check alone admitted ${how}`);
  }
});

test("the guard step checker refuses every neutered guard", () => {
  const good = [
    "      - name: refuse an agent actor",
    "        env:",
    "          ACTOR: ${{ github.actor }}",
    "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}",
    "        run: |",
    "          set -euo pipefail",
    '          for who in "$ACTOR" "$TRIGGERING_ACTOR"; do',
    "            node .agent-guard/scripts/agent-guard.mjs dispatch \\",
    "              --policy .agent-guard/scripts/agent-policy.json \\",
    '              --actor "$who" --workflow x.yml',
    "          done",
    "",
    "      - name: next",
    "        run: echo next",
  ].join("\n");
  assert.deepEqual(guardStepFindings(good, "x.yml"), [], "premise");
  for (const [how, text] of [
    ["continue-on-error", good.replace("        env:\n", "        continue-on-error: true\n        env:\n")],
    ["step-level if", good.replace("        env:\n", "        if: false\n        env:\n")],
    ["|| true", good.replace("--workflow x.yml", "--workflow x.yml || true")],
    ["if false; then", good.replace("            node .agent", "            if false; then node .agent").replace("--workflow x.yml\n", "--workflow x.yml; fi\n")],
    ["no set -e", good.replace("          set -euo pipefail\n", "")],
    ["constant actor", good.replace('--actor "$who"', "--actor octocat")],
    ["one actor", good.replace(' "$TRIGGERING_ACTOR"; do', "; do")],
    ["env rebound", good.replace("ACTOR: ${{ github.actor }}", "ACTOR: someone")],
    ["multi-line if false around the call", good.replace("            node .agent", "            if false; then\n            node .agent").replace("--workflow x.yml\n", "--workflow x.yml\n            fi\n")],
    ["exit 0 before the call", good.replace("            node .agent", "            exit 0\n            node .agent")],
    ["&& continue before the call", good.replace("            node .agent", '            [ "$who" = octocat ] && continue\n            node .agent')],
    ["shell: bash {0}", good.replace("        run: |\n", "        shell: bash {0}\n        run: |\n")],
    ["the loop's actor reassigned before the call", good.replace("            node .agent", "            who=octocat\n            node .agent")],
    ["exit 0 before the loop", good.replace("          set -euo pipefail\n", "          set -euo pipefail\n          exit 0\n")],
    ["set +e after set -euo pipefail", good.replace("          set -euo pipefail\n", "          set -euo pipefail\n          set +e\n")],
    ["set +o errexit", good.replace("          set -euo pipefail\n", "          set -euo pipefail\n          set +o errexit\n")],
    ["node() defined before the loop", good.replace("          set -euo pipefail\n", "          set -euo pipefail\n          node() { :; }\n")],
    ["alias node=true", good.replace("          set -euo pipefail\n", "          set -euo pipefail\n          alias node=true\n")],
    ["a trap", good.replace("          set -euo pipefail\n", "          set -euo pipefail\n          trap '' ERR\n")],
    ["BASH_ENV in env", good.replace("          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n", "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n          BASH_ENV: /tmp/x\n")],
    ["NODE_OPTIONS in env", good.replace("          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n", "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n          NODE_OPTIONS: --require /tmp/x.js\n")],
    ["step working-directory", good.replace("        run: |\n", "        working-directory: /tmp/elsewhere\n        run: |\n")],
    ["job defaults.run.working-directory", `jobs:\n  guard:\n    defaults:\n      run:\n        working-directory: /tmp/elsewhere\n    steps:\n${good}`],
    ["workflow defaults.run.shell", `defaults:\n  run:\n    shell: bash {0}\njobs:\n  guard:\n    steps:\n${good}`],
    ["a command after the call inside the loop", good.replace("--workflow x.yml\n", "--workflow x.yml\n            true\n")],
  ]) {
    assert.notEqual(text, good, `premise: the ${how} fixture changed the step`);
    assert.ok(guardStepFindings(text, "x.yml").length > 0, `a guard step neutered by ${how} was admitted`);
  }
});

test("the dispatch judge is read from the command, not from a comment or another workflow's name", () => {
  const live = [
    "      - run: |",
    "          node .agent-guard/scripts/agent-guard.mjs dispatch \\",
    "            --policy .agent-guard/scripts/agent-policy.json \\",
    '            --actor "$who" --workflow deploy.yml',
  ].join("\n");
  assert.deepEqual(dispatchJudgeCalls(live), ["deploy.yml"]);
  const commented = live.split("\n").map((line, i) => (i === 0 ? line : `#${line}`)).join("\n");
  assert.deepEqual(dispatchJudgeCalls(commented), [], "a commented-out guard was read as a guard");
  assert.deepEqual(dispatchJudgeCalls(live.replace("deploy.yml", "infra.yml")), ["infra.yml"]);
  assert.deepEqual(dispatchJudgeCalls(live.replace(" dispatch", " range")), [], "another subcommand was read as dispatch");
});

test("every workflow refused to agents runs the dispatch judge on itself before authenticating", () => {
  const refused = POLICY.dispatch_refused_for_agents.workflows;
  assert.ok(refused.length >= 6, `premise: the policy refuses the deploying workflows, found ${refused}`);
  for (const workflow of refused) {
    const text = readFileSync(new URL(`../.github/workflows/${workflow}`, import.meta.url), "utf8");
    const calls = dispatchJudgeCalls(text);
    assert.ok(calls.length > 0, `${workflow} does not run agent-guard.mjs dispatch`);
    for (const named of calls) {
      assert.equal(named, workflow, `${workflow} runs the dispatch judge under another workflow's name, ${named}`);
    }
    assert.deepEqual(guardStepFindings(text, workflow), [], `${workflow}'s guard step is neutered`);
    assert.deepEqual(pinnedJobFindings(text, workflow, pinnedJob(workflow)), [], `${workflow}'s guard job is not its pin`);
    assert.deepEqual(workflowHeaderFindings(text, workflow, pinnedHeader(workflow)), [], `${workflow}'s top level is not its pin`);
    const guard = text.indexOf(`--workflow ${workflow}`);
    const auth = text.indexOf("google-github-actions/auth");
    assert.ok(auth < 0 || guard < auth, `${workflow} authenticates before it refuses an agent`);
  }
});

// The committed sandbox workflow is held to the same rule, by running the
// judge on it rather than reading its text here.
test("the committed agent sandbox workflow passes the sandbox rule", () => {
  const text = readFileSync(new URL("../.github/workflows/agent-sandbox.yml", import.meta.url), "utf8");
  assert.ok(text.includes("agent-lanes.mjs"), "premise: this is the sandbox that runs lanes");
  assert.deepEqual(judgeSandboxWorkflow(text), []);
});

test("the command refuses a protected agent change and admits it once approved", () => {
  const dir = mkdtempSync(join(tmpdir(), "agent-guard-"));
  try {
    const write = (name, value) => {
      writeFileSync(join(dir, name), JSON.stringify(value));
      return join(dir, name);
    };
    const policy = new URL("./agent-policy.json", import.meta.url).pathname;
    const files = write("files.json", [{ filename: ".claude/settings.json" }]);
    const commits = write("commits.json", [agentCommit("technical-writer")]);
    const none = write("none.json", []);
    const approved = write("approved.json", [approval("dana")]);
    const perms = write("perms.json", PERMS);
    const quiet = { out: () => {}, err: () => {} };
    const args = (reviews) => ["change", "--policy", policy, "--head-ref", "claude/x", "--head-sha", HEAD, "--files", files, "--commits", commits, "--reviews", reviews, "--permissions", perms];
    // technical-writer may edit .claude/**/*.md only; settings.json is outside.
    assert.equal(main(args(none), quiet), 1);
    assert.equal(main(args(approved), quiet), 1, "approval does not widen a role");
    const md = write("md.json", [{ filename: ".claude/agents/technical-writer.md" }]);
    const mdArgs = (reviews) => ["change", "--policy", policy, "--head-ref", "claude/x", "--head-sha", HEAD, "--files", md, "--commits", commits, "--reviews", reviews, "--permissions", perms];
    assert.equal(main(mdArgs(none), quiet), 1, "protected and unapproved");
    assert.equal(main(mdArgs(approved), quiet), 0, "protected, inside the role, approved");
    assert.equal(main(["dispatch", "--policy", policy, "--actor", "claude-bot", "--workflow", "deploy.yml"], quiet), 1);
    assert.equal(main(["dispatch", "--policy", policy, "--actor", "dana", "--workflow", "deploy.yml"], quiet), 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// ADR 0124 §1 at the command line: the status GitHub returns on each file is
// what tells a new record from an edit. Mutation: ignore `status` when the
// command builds `added`.
test("the command admits an agent's new decision record and refuses the same record edited, renamed or bare", () => {
  const dir = mkdtempSync(join(tmpdir(), "agent-guard-"));
  try {
    const write = (name, value) => {
      writeFileSync(join(dir, name), JSON.stringify(value));
      return join(dir, name);
    };
    const policy = new URL("./agent-policy.json", import.meta.url).pathname;
    // No role on the commit, so only the protection decides the verdict.
    const commits = write("commits.json", [agentCommit()]);
    const none = write("none.json", []);
    const perms = write("perms.json", PERMS);
    const quiet = { out: () => {}, err: () => {} };
    const run = (files) => main(["change", "--policy", policy, "--head-ref", "claude/x", "--head-sha", HEAD, "--files", files, "--commits", commits, "--reviews", none, "--permissions", perms], quiet);
    const added = write("added.json", [{ filename: "docs/adr/0124-an-example.md", status: "added" }, { filename: "docs/adr/README.md", status: "modified" }]);
    assert.equal(run(added), 0, "a new record and its index row");
    const edited = write("edited.json", [{ filename: "docs/adr/0124-an-example.md", status: "modified" }]);
    assert.equal(run(edited), 1, "an accepted record rewritten");
    const renamed = write("renamed.json", [{ filename: "docs/adr/0125-moved.md", status: "renamed", previous_filename: ".claude/rules/01-security-and-safety.md" }]);
    assert.equal(run(renamed), 1, "a rule file moved under a record's name is judged on the path it left");
    const bare = write("bare.json", ["docs/adr/0124-an-example.md"]);
    assert.equal(run(bare), 1, "a bare path carries no status");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// GOV-9067: an approval counts only from a writer. Mutation: drop the
// permission clause in approvedByAPerson.
test("an approval from a reviewer without write access, or one nobody could vouch for, does not count", () => {
  const judge = (reviews, permissions) =>
    judgeChange({
      policy: POLICY, permissions, headRef: "claude/x", headSha: HEAD,
      files: [".claude/agents/technical-writer.md"], commits: [agentCommit("technical-writer")], reviews,
    }).refusals;
  assert.deepEqual(judge([approval("dana")], PERMS), [], "premise: a writer's approval admits it");
  assert.equal(judge([approval("rita")], PERMS).length, 1, "a read-only collaborator");
  assert.equal(judge([approval("mallory")], PERMS).length, 1, "a login the workflow could not read");
  assert.equal(judge([approval("dana")], undefined).length, 1, "no permission map at all");
});

const rangeEntry = (sha, commit, files, pr = null) => ({ sha, ...commit, files, pr });
const pr = (reviews) => ({ head_sha: HEAD, head_ref: "claude/x", reviews, permissions: PERMS });

// The deploy gate used to judge only the deployed commit's first-parent diff.
// Mutation: judge only the last entry of the range.
test("every commit in a deployed range is judged, not only the last", () => {
  const clean = rangeEntry("b".repeat(40), personCommit, ["backend/crates/runtime/qip-kernel/src/cycle.rs"]);
  const earlier = rangeEntry("c".repeat(40), agentCommit("cloud-platform-engineer"), ["infrastructure/terraform/variables.tf"], pr([]));
  assert.deepEqual(judgeRange({ policy: POLICY, entries: [clean] }).refusals, [], "premise: a clean range passes");
  const { agent, refusals } = judgeRange({ policy: POLICY, entries: [earlier, clean] });
  assert.ok(agent);
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /^cccccccccccc: an agent-authored change touches protected paths/);
  // The same commit, approved by a writer on its pull request's head, passes.
  const approved = rangeEntry("c".repeat(40), agentCommit("cloud-platform-engineer"), ["infrastructure/terraform/variables.tf"], pr([approval("erin")]));
  assert.deepEqual(judgeRange({ policy: POLICY, entries: [approved, clean] }).refusals, []);
});

// Mutation: let a commit with no PR borrow another commit's approval, or skip
// an entry whose file list is missing.
test("a commit pushed straight to the branch has no approval to show, and an entry without files is refused", () => {
  const pushed = rangeEntry("d".repeat(40), personCommit, [".github/workflows/deploy.yml"]);
  // Beside it, a pull request a writer approved on the same head sha: its
  // approval must not be lent to the pushed commit.
  const reviewed = rangeEntry("f".repeat(40), personCommit, [".github/workflows/ci.yml"], pr([approval("erin")]));
  const { refusals } = judgeRange({ policy: POLICY, entries: [reviewed, pushed] });
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /^dddddddddddd: /);
  const blind = { sha: "e".repeat(40), ...personCommit, pr: null };
  assert.match(judgeRange({ policy: POLICY, entries: [blind] }).refusals[0], /file list is missing/);
});

test("the range command refuses an empty range and a protected agent commit", () => {
  const dir = mkdtempSync(join(tmpdir(), "agent-guard-range-"));
  try {
    const policy = new URL("./agent-policy.json", import.meta.url).pathname;
    const write = (name, value) => {
      writeFileSync(join(dir, name), JSON.stringify(value));
      return join(dir, name);
    };
    const quiet = { out: () => {}, err: () => {} };
    const run = (path) => main(["range", "--policy", policy, "--range", path], quiet);
    assert.equal(run(write("clean.json", [rangeEntry("b".repeat(40), personCommit, ["README.md"])])), 0);
    assert.equal(run(write("empty.json", [])), 1);
    assert.equal(run(write("bad.json", [rangeEntry("c".repeat(40), agentCommit("technical-writer"), [".claude/settings.json"], pr([]))])), 1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// Mutation: drop the retry loop (attempts fixed at 1), or retry a 4xx, or
// return `undefined` after the last attempt instead of throwing. deploy.yml
// run 264 died on one empty body in ~3,000 calls; the gate now asks again,
// a bounded number of times, and still refuses when every attempt fails.
test("ghApi retries an empty or failed response a bounded number of times and never answers with nothing", () => {
  const calls = [];
  const sleeps = [];
  const fake = (...answers) => () => {
    calls.push(1);
    return answers.shift() ?? { status: 0, stdout: "" };
  };
  const good = { status: 0, stdout: '[{"number": 7}]' };
  const sleep = (ms) => sleeps.push(ms);
  // Empty body, then a server error, then the answer: three attempts, two waits.
  const flaky = fake({ status: 0, stdout: "" }, { status: 1, stderr: "gh: HTTP 502: Bad Gateway" }, good);
  assert.deepEqual(ghApi("repos/o/r/commits/abc/pulls", { spawn: flaky, sleep }), [{ number: 7 }]);
  assert.equal(calls.length, 3);
  assert.deepEqual(sleeps, [1000, 2000], "backoff doubles between attempts");
  // Every attempt empty: refused, after exactly `attempts` tries.
  calls.length = 0;
  assert.throws(() => ghApi("repos/o/r/x", { spawn: fake(), sleep, attempts: 3 }), /unparseable body/);
  assert.equal(calls.length, 3);
  // A 4xx is final: one attempt, no retry — asking again does not change a 404.
  calls.length = 0;
  assert.throws(() => ghApi("repos/o/r/x", { spawn: fake({ status: 1, stderr: "gh: HTTP 404: Not Found" }), sleep }), /404/);
  assert.equal(calls.length, 1);
});

/**
 * A fake GitHub API: two commits, the first merged through PR 7. The compare
 * answer is pages, as `gh api --paginate --slurp` returns it; `split` puts
 * each commit on its own page, the shape a range over 250 commits takes.
 */
function fakeApi({ total = 2, split = false, repeat = false } = {}) {
  const B = "b".repeat(40);
  const C = "c".repeat(40);
  const first = { sha: B, ...agentCommit("technical-writer") };
  const second = repeat ? first : { sha: C, ...personCommit };
  const compare = split
    ? [{ total_commits: total, commits: [first] }, { total_commits: total, commits: [second] }]
    : [{ total_commits: total, commits: [first, second] }];
  const routes = {
    [`repos/o/r/compare/${"0".repeat(40)}...${C}?per_page=100`]: compare,
    [`repos/o/r/commits/${B}`]: [{ files: [{ filename: ".claude/settings.json" }] }],
    [`repos/o/r/commits/${C}`]: [{ files: [{ filename: "README.md" }] }],
    [`repos/o/r/commits/${B}/pulls`]: [{ number: 7, merged_at: "2026-10-11T00:00:00Z" }],
    [`repos/o/r/commits/${C}/pulls`]: [],
    "repos/o/r/pulls/7": { head: { sha: HEAD, ref: "claude/x" } },
    "repos/o/r/pulls/7/reviews?per_page=100": [[approval("dana"), approval("rita")]],
    "repos/o/r/collaborators/dana/permission": { permission: "write" },
  };
  return (path) => {
    if (!(path in routes)) throw new Error(`no route ${path}`);
    return routes[path];
  };
}

// Mutation: drop the truncation check, or attach the PR to the wrong commit,
// or let an unreadable permission default to a writer's.
test("a range is gathered commit by commit with each one's own pull request, and a truncated range is refused", () => {
  const entries = gatherRange({ api: fakeApi(), repository: "o/r", base: "0".repeat(40), head: "c".repeat(40) });
  assert.equal(entries.length, 2);
  assert.deepEqual(entries[0].files, [".claude/settings.json"]);
  assert.equal(entries[0].pr.head_ref, "claude/x");
  assert.deepEqual(entries[0].pr.permissions, { dana: "write" }, "rita's permission could not be read and is absent");
  assert.equal(entries[1].pr, null);
  assert.throws(() => gatherRange({ api: fakeApi({ total: 300 }), repository: "o/r", base: "0".repeat(40), head: "c".repeat(40) }), /judge it in parts/);
  assert.throws(() => gatherRange({ api: fakeApi({ repeat: true }), repository: "o/r", base: "0".repeat(40), head: "c".repeat(40) }), /judge it in parts/, "a page repeated in place of another is not the whole range");
  // technical-writer may not touch settings.json even approved: the gathered
  // range is refused for the earlier commit, which a first-parent check skipped.
  const { refusals } = judgeRange({ policy: POLICY, entries });
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /^bbbbbbbbbbbb: the technical-writer role/);
});

// Mutation: read only the first page of the compare answer. deploy.yml run
// 262 refused a 1,456-commit range on the single-response limit; a range the
// API pages through must be judged whole, the later pages included.
test("a range the compare endpoint pages through is gathered whole, and its later pages are judged", () => {
  const entries = gatherRange({ api: fakeApi({ split: true }), repository: "o/r", base: "0".repeat(40), head: "c".repeat(40) });
  assert.equal(entries.length, 2, "the commit on the second page was gathered");
  assert.equal(entries[1].sha, "c".repeat(40));
  assert.equal(entries[1].pr, null);
  const { refusals } = judgeRange({ policy: POLICY, entries });
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /^bbbbbbbbbbbb: the technical-writer role/);
});

// CICD-9083: the committed round-3 manifest is the one the guard reads, and
// an agent commit naming its lane is held to that lane's territory.
const LANES = loadLanes(POLICY, new URL("./agent-policy.json", import.meta.url).pathname);
const laneCommit = (role, lane) => ({
  commit: {
    author: { name: "Claude", email: "noreply@anthropic.com" },
    message: `Do a thing\n\nAgent-Role: ${role}\nAgent-Lane: ${lane}\nCo-Authored-By: Claude <noreply@anthropic.com>\n`,
  },
});

// Mutation: drop the lane check (1b) in judgeChange.
test("an agent commit outside its declared lane's territory is refused, and inside it is admitted", () => {
  assert.ok(LANES.lanes?.has("r3-capital-code"), `premise: the committed manifest loads (${LANES.problem})`);
  const judge = (files) =>
    judgeChange({
      policy: POLICY, permissions: PERMS, lanes: LANES, headRef: "ccr-dc3c4d84-dayxv0-r3-capital", headSha: HEAD,
      files, commits: [laneCommit("backend-engineer", "r3-capital-code")], reviews: [],
    }).refusals;
  assert.deepEqual(judge(["backend/crates/services/qip-risk-engine/src/pretrade.rs"]), []);
  // Inside the backend-engineer role, outside the capital lane: the trust
  // lane's file. This is the overlap the plan ruled out, arriving anyway.
  const refusals = judge(["backend/crates/runtime/qip-kernel/src/model_serving.rs"]);
  assert.equal(refusals.length, 1);
  assert.match(refusals[0], /the r3-capital-code lane does not own: backend\/crates\/runtime\/qip-kernel\/src\/model_serving\.rs/);
});

// Mutation: skip an unknown lane, or treat an unreadable manifest as no lanes.
test("a commit naming a lane the manifest lacks, or with no readable manifest, is refused", () => {
  const judge = (lanes, id) =>
    judgeChange({
      policy: POLICY, permissions: PERMS, lanes, headRef: "x", headSha: HEAD,
      files: ["backend/crates/services/qip-risk-engine/src/pretrade.rs"], commits: [laneCommit("backend-engineer", id)], reviews: [],
    }).refusals;
  assert.match(judge(LANES, "r9-nobody")[0], /does not define/);
  const unreadable = loadLanes(POLICY, "/nowhere/scripts/agent-policy.json");
  assert.ok(unreadable.problem);
  assert.match(judge(unreadable, "r3-capital-code")[0], /cannot be read/);
  assert.ok(loadLanes({ lane_manifest: { path: "../etc/passwd" } }, "scripts/agent-policy.json").problem);
});

// CICD-9072. A change carrying both a coder's and a reviewer's commit must name
// two models. Mutation: delete the `shared.length > 0` refusal in judgeChange
// (the same-model change is admitted), or the `unnamed` refusal (a missing
// trailer is admitted).
test("a reviewer role commit must name a different model from the coder role commit it reviews", () => {
  const commit = (role, model) => ({
    commit: {
      author: { name: "Claude", email: "noreply@anthropic.com" },
      message: `Do a thing\n\nCo-Authored-By: Claude <noreply@anthropic.com>\nAgent-Role: ${role}${model ? `\nAgent-Model: ${model}` : ""}\n`,
    },
  });
  const judge = (commits) =>
    judgeChange({
      policy: POLICY, permissions: PERMS, headRef: "claude/x", headSha: HEAD,
      files: [], commits, reviews: [approval("dana")],
    }).refusals;
  // Premise: the independent pair, and a lone coder, are both admitted.
  assert.deepEqual(judge([commit("backend-engineer", "model-a"), commit("code-reviewer", "model-b")]), []);
  assert.deepEqual(judge([commit("backend-engineer")]), []);

  const same = judge([commit("backend-engineer", "Model-A"), commit("code-reviewer", "model-a")]);
  assert.equal(same.length, 1);
  assert.match(same[0], /reviewer-role commit names the same model as a coder-role commit \(model-a\)/);

  const unnamed = judge([commit("backend-engineer", "model-a"), commit("code-reviewer")]);
  assert.equal(unnamed.length, 1);
  assert.match(unnamed[0], /carry no Agent-Model trailer/);
});

// CICD-9083. An agent commit with no Agent-Lane trailer was held to no lane.
// Mutation: drop the 1c check in judgeChange (an unlaned commit after the
// instant is admitted), or compare with `>` against the commit date while a
// commit at exactly the instant is refused (the boundary moves), or treat an
// unreadable instant as off.
test("after the policy's trailer instant, an agent commit with no lane trailer is refused", () => {
  const at = (date, lane) => ({
    commit: {
      author: { name: "Claude", email: "noreply@anthropic.com" },
      committer: { name: "Claude", email: "noreply@anthropic.com", date },
      message: `Do a thing\n\n${lane ? `Agent-Lane: ${lane}\n` : ""}Co-Authored-By: Claude <noreply@anthropic.com>\n`,
    },
  });
  const policy = (instant) => ({ ...POLICY, lane_manifest: { ...POLICY.lane_manifest, trailer_required_after: instant } });
  const judge = (instant, commits) =>
    judgeChange({
      policy: policy(instant), permissions: PERMS, lanes: LANES, headRef: "x", headSha: HEAD,
      files: ["backend/crates/services/qip-risk-engine/src/pretrade.rs"], commits, reviews: [],
    }).refusals;
  // Premise: the committed policy leaves the switch off, and off judges nothing.
  assert.equal(POLICY.lane_manifest.trailer_required_after, null);
  assert.deepEqual(judge(null, [at("2026-11-01T00:00:00Z")]), []);

  const instant = "2026-11-01T00:00:00Z";
  // Before the instant: history passes.
  assert.deepEqual(judge(instant, [at("2026-10-31T23:59:59Z")]), []);
  // At and after it, with no trailer: refused.
  for (const date of [instant, "2026-11-02T00:00:00Z", undefined]) {
    const refusals = judge(instant, [at(date)]);
    assert.equal(refusals.length, 1, `a commit dated ${date} with no lane trailer was admitted`);
    assert.match(refusals[0], /carry no Agent-Lane trailer/);
  }
  // After it, carrying a lane the manifest defines and owns the file: admitted.
  assert.deepEqual(judge(instant, [at("2026-11-02T00:00:00Z", "r3-capital-code")]), []);
  // A merge commit is the merge button's, not a lane's.
  assert.deepEqual(judge(instant, [{ ...at("2026-11-02T00:00:00Z"), parents: [{}, {}] }]), []);
  // A switch nobody can read is not off.
  assert.match(judge("soon", [at("2026-10-01T00:00:00Z", "r3-capital-code")])[0], /is not a date/);
});
