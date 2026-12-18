/**
 * Tests for `ambient-storm.mjs` (R12-COVERAGE-7184). Registered by
 * `harness.test.mjs`, which the scripts job runs.
 *
 * The judgement is pure, so each test builds two reads of Prometheus text and
 * asks `judgeWindow`. The healthy window is admitted first (the premise);
 * then the one thing each check exists to catch is made. Each test names the
 * mutation of `ambient-storm.mjs` that should make it fail.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { loadBounds, histogramWithin, judgeWindow, run } from "./ambient-storm.mjs";
import { parsePrometheus } from "./harness.mjs";

const BOUNDS = loadBounds();

/** A cumulative histogram in exposition text: `at` maps le -> cumulative count. */
function histogram(name, at, total) {
  const lines = Object.entries(at).map(([le, n]) => `${name}_bucket{le="${le}"} ${n}`);
  lines.push(`${name}_bucket{le="+Inf"} ${total}`, `${name}_sum 1`, `${name}_count ${total}`);
  return lines.join("\n");
}
const node = (at, total, halted = 0) => parsePrometheus([histogram(BOUNDS.reflex.series, at, total), `${BOUNDS.reflex.halted_series}{source="policy"} ${halted}`].join("\n"));
const ledger = (at, total) => parsePrometheus(histogram(BOUNDS.ledger.series, at, total));
const brain = (n) => parsePrometheus(`${BOUNDS.storm.series}{pathway="x"} ${n}`);

const before = () => ({ deepbrain: brain(10), node: node({ 10: 100, 50: 100 }, 100), ledger: ledger({ 10: 1000, 100: 1000 }, 1000) });
const healthyAfter = () => ({ deepbrain: brain(40), node: node({ 10: 2100, 50: 2100 }, 2100), ledger: ledger({ 10: 3000, 100: 3000 }, 3000) });
const failing = (checks) => checks.filter((c) => !c.ok).map((c) => c.name);

test("a window where ambient work ran and the reflex and ledger stayed within their bounds holds", () => {
  const checks = judgeWindow(BOUNDS, before(), healthyAfter());
  assert.equal(checks.length, 4, "premise: all four checks were made");
  assert.deepEqual(failing(checks), []);
});

// Mutation: delete the storm check, or make `>=` always true.
test("a window with no ambient work fails: it proves nothing about starvation", () => {
  const after = { ...healthyAfter(), deepbrain: brain(10) };
  assert.deepEqual(failing(judgeWindow(BOUNDS, before(), after)), ["an ambient storm ran"]);
});

// Mutation: compare against the cumulative total instead of the window's delta.
test("the reflex's bound is judged on the window, not on its whole history", () => {
  // 100 old observations all fast; in the window 2000 more with 5% over the bound.
  const after = { ...healthyAfter(), node: node({ 10: 2000, 50: 2000 }, 2100) };
  const failed = failing(judgeWindow(BOUNDS, before(), after));
  assert.equal(failed.length, 1, failed.join("; "));
  assert.match(failed[0], /the reflex: p99 within 50 ms/);
});

// Mutation: weaken `>=` to `>` or the quantile to a lower constant. The ledger's
// objective is p99.9, so 3 slow in 2000 (99.85%) breaches and 1 in 2000 (99.95%) does not.
test("the ledger's p99.9 boundary: one slow commit in two thousand holds, three do not", () => {
  const withSlow = (slow) => ({ ...healthyAfter(), ledger: ledger({ 10: 1000 + 2000 - slow, 100: 1000 + 2000 - slow }, 3000) });
  assert.deepEqual(failing(judgeWindow(BOUNDS, before(), withSlow(1))), []);
  assert.equal(failing(judgeWindow(BOUNDS, before(), withSlow(3))).length, 1);
});

// Mutation: use the first bucket at or above the bound instead of the last at or below it.
test("a histogram too coarse to show the bound is refused rather than flattered", () => {
  const coarseBefore = { ...before(), node: node({ 25: 100, 100: 100 }, 100) };
  const coarseAfter = { ...healthyAfter(), node: node({ 25: 100 + 1600, 100: 2100 }, 2100) };
  const failed = failing(judgeWindow(BOUNDS, coarseBefore, coarseAfter));
  assert.equal(failed.length, 1, "80% at le=25 is under the 99% bar even though everything is under le=100");
  const noBucket = { ...healthyAfter(), node: node({ 100: 2100 }, 2100) };
  const noBucketBefore = { ...before(), node: node({ 100: 100 }, 100) };
  assert.match(failing(judgeWindow(BOUNDS, noBucketBefore, noBucket))[0], /histogram resolves 50 ms/);
});

// Mutation: drop the work-in-window check.
test("a node or ledger that ran nothing in the window fails", () => {
  const idle = { ...healthyAfter(), node: before().node, ledger: before().ledger };
  assert.deepEqual(failing(judgeWindow(BOUNDS, before(), idle)), ["the reflex ran work in the window", "the ledger ran work in the window"]);
});

// Mutation: drop the halted check, or read it as `<= 1`.
test("a halted node fails even when its passes were fast", () => {
  const after = { ...healthyAfter(), node: node({ 10: 2100, 50: 2100 }, 2100, 1) };
  assert.deepEqual(failing(judgeWindow(BOUNDS, before(), after)), ["the node is not halted"]);
});

// Mutation: treat a missing series as zero or as passing.
test("a series a target does not expose fails every check that needs it", () => {
  const blind = { deepbrain: parsePrometheus("other 1"), node: parsePrometheus("other 1"), ledger: parsePrometheus("other 1") };
  const checks = judgeWindow(BOUNDS, blind, blind);
  assert.equal(checks.length, 4);
  assert.equal(failing(checks).length, 4, failing(checks).join("; "));
  assert.ok(checks.every((c) => /not exposed/.test(c.detail)), `each refusal says the series is missing: ${checks.map((c) => c.detail)}`);
  assert.equal(histogramWithin(parsePrometheus("other 1"), "x", 50), null);
});

test("the bounds are read from the committed file and equal the objectives the observability library commits", () => {
  assert.equal(BOUNDS.reflex.bound_ms, 50);
  assert.equal(BOUNDS.reflex.quantile, 0.99);
  assert.equal(BOUNDS.ledger.bound_ms, 100);
  assert.equal(BOUNDS.ledger.quantile, 0.999);
});

// Mutation: let an unreachable target count as no evidence of harm.
test("an unreachable target fails the whole run before any window is judged, and a served one is judged", async () => {
  const down = await run({ deepbrain: "http://127.0.0.1:1", node: "http://127.0.0.1:1", ledger: "http://127.0.0.1:1", windowMs: 1, sleep: () => Promise.resolve() });
  assert.equal(down.held, false);
  assert.equal(down.checks.length, 3);
  assert.ok(down.checks.every((c) => !c.ok && /answered/.test(c.detail)));

  const serve = async (bodies) => {
    let n = 0;
    const server = createServer((req, res) => { res.writeHead(req.url === "/metrics" ? 200 : 404).end(req.url === "/metrics" ? bodies[Math.min(n++, bodies.length - 1)] : ""); });
    await new Promise((r) => server.listen(0, "127.0.0.1", r));
    return { url: `http://127.0.0.1:${server.address().port}`, close: () => new Promise((r) => server.close(r)) };
  };
  const text = (samples) => Object.entries(samples).map(([k, v]) => `${k} ${v}`).join("\n");
  const d = await serve([text({ [BOUNDS.storm.series]: 1 }), text({ [BOUNDS.storm.series]: 9 })]);
  const nd = await serve([[histogram(BOUNDS.reflex.series, { 50: 10 }, 10), `${BOUNDS.reflex.halted_series} 0`].join("\n"), [histogram(BOUNDS.reflex.series, { 50: 60 }, 60), `${BOUNDS.reflex.halted_series} 0`].join("\n")]);
  const l = await serve([histogram(BOUNDS.ledger.series, { 100: 5 }, 5), histogram(BOUNDS.ledger.series, { 100: 25 }, 25)]);
  try {
    const record = await run({ deepbrain: d.url, node: nd.url, ledger: l.url, windowMs: 1, sleep: () => Promise.resolve() });
    assert.equal(record.held, true, JSON.stringify(record.checks, null, 1));
  } finally { await Promise.all([d.close(), nd.close(), l.close()]); }
});
