/**
 * Tests for `node-independence.mjs` (R12-COVERAGE-7149). Registered by
 * `harness.test.mjs`, which the scripts job runs.
 *
 * A stand-in node serves the two series the check reads. `needsBrain` is the
 * failure this check exists to catch: a node whose passes stop (and which
 * halts) because no cognitive-lane process answers it. Each test names the
 * mutation of `node-independence.mjs` that should make it fail.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { brainReferences, check, judgeRunning, judgeStatic, readNodeConfig } from "./node-independence.mjs";

async function standInNode({ passes, halted = 0, expose = true }) {
  let n = 0;
  const server = createServer((req, res) => {
    if (req.url !== "/metrics" || !expose) { res.writeHead(404).end(); return; }
    n += 1;
    res.writeHead(200).end(`qip_edge_work_passes_total ${passes(n)}\nqip_edge_halted{source="kill_switch"} 0\nqip_edge_halted{source="policy"} ${halted}\n`);
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { url: `http://127.0.0.1:${server.address().port}`, close: () => new Promise((r) => server.close(r)) };
}
const instant = () => Promise.resolve();

test("a node whose passes rise with no cognitive lane holds", async () => {
  const node = await standInNode({ passes: (n) => n * 10 });
  try {
    const checks = await judgeRunning(node.url, { waitMs: 1, sleep: instant });
    assert.equal(checks.length, 3, "premise: all three running checks ran");
    assert.ok(checks.every((c) => c.ok), JSON.stringify(checks));
  } finally { await node.close(); }
});

// Mutation: `after > before` -> `after >= before` makes this pass.
test("a node whose passes stall because it waits on a brain fails", async () => {
  const node = await standInNode({ passes: () => 7 });
  try {
    const checks = await judgeRunning(node.url, { waitMs: 1, sleep: instant });
    const passes = checks.find((c) => /keeps running passes/.test(c.name));
    assert.equal(passes.ok, false);
    assert.match(passes.detail, /7 -> 7/);
  } finally { await node.close(); }
});

// Mutation: `halted === 0` -> `true`.
test("a node halted for a missing brain fails even while its passes rise", async () => {
  const node = await standInNode({ passes: (n) => n, halted: 1 });
  try {
    const checks = await judgeRunning(node.url, { waitMs: 1, sleep: instant });
    assert.equal(checks.find((c) => /not halted/.test(c.name)).ok, false);
    assert.equal(checks.find((c) => /keeps running passes/.test(c.name)).ok, true, "adjacent check is unaffected");
  } finally { await node.close(); }
});

// Mutation: return ok when the series is absent (treat null as zero or as pass).
test("an unreachable node and a node that does not expose the series each fail, never pass", async () => {
  const down = await judgeRunning("http://127.0.0.1:1", { waitMs: 1, sleep: instant });
  assert.equal(down.every((c) => !c.ok), true, JSON.stringify(down));
  const silent = await standInNode({ passes: (n) => n, expose: false });
  try {
    assert.equal((await judgeRunning(silent.url, { waitMs: 1, sleep: instant })).some((c) => c.ok), false);
  } finally { await silent.close(); }
  const missing = createServer((_, res) => res.writeHead(200).end("other_series 1\n"));
  await new Promise((r) => missing.listen(0, "127.0.0.1", r));
  try {
    const checks = await judgeRunning(`http://127.0.0.1:${missing.address().port}`, { waitMs: 1, sleep: instant });
    assert.equal(checks.filter((c) => !c.ok).length, 2, JSON.stringify(checks));
    assert.ok(checks.filter((c) => !c.ok).every((c) => /not exposed/.test(c.detail)), "the refusal says the series is missing");
  } finally { await new Promise((r) => missing.close(r)); }
});

test("a node address that is not loopback is refused before any request", async () => {
  const checks = await judgeRunning("http://203.0.113.9:8080", { waitMs: 1, sleep: instant });
  assert.equal(checks[0].ok, false);
  assert.match(checks[0].detail, /not a loopback/);
});

// Mutation: drop the comment filter, or the BRAIN pattern, in brainReferences.
test("the committed node configuration names no brain, and one that does is caught while a comment is not", () => {
  const real = judgeStatic(readNodeConfig());
  assert.equal(real.length, 3, "premise: three files were read");
  assert.ok(real.every((c) => c.ok), JSON.stringify(real));
  assert.equal(brainReferences("let url = env(\"QIP_DEEPBRAIN_URL\");").length, 1);
  assert.equal(brainReferences("QIP_FASTBRAIN_ENDPOINT=http://x").length, 1);
  assert.equal(brainReferences("# the node never calls qip-deepbrain").length, 0);
  assert.equal(brainReferences("// qip-fastbrain is not a dependency").length, 0);
  const bad = judgeStatic({ "node.rs": "fn f() {}\nlet u = \"http://qip-deepbrain:8080\";" });
  assert.equal(bad[0].ok, false);
  assert.match(bad[0].detail, /line 2/);
});

test("the full check holds only when static and running both hold", async () => {
  const good = await standInNode({ passes: (n) => n });
  try {
    const record = await check({ node: good.url, waitMs: 1, sleep: instant });
    assert.equal(record.held, true, JSON.stringify(record.checks));
    assert.equal(record.checks.length, 6);
  } finally { await good.close(); }
  const stalled = await standInNode({ passes: () => 1 });
  try {
    assert.equal((await check({ node: stalled.url, waitMs: 1, sleep: instant })).held, false);
  } finally { await stalled.close(); }
});
