#!/usr/bin/env node
/**
 * The reflex lane's independent-deployment check (R12-COVERAGE-7149).
 *
 *   node scripts/game-day/node-independence.mjs --node http://127.0.0.1:<health port> [--wait-ms 5000]
 *
 * "Fast reflex lane and slow cognitive lane are independently deployable"
 * has two halves, and this holds both:
 *
 *   static  — read from the committed tree, no node needed. Neither the
 *             edge node's own configuration surface (its `main.rs` and
 *             `pass.rs`) nor the unit its startup script renders names an
 *             endpoint of qip-fastbrain or qip-deepbrain. A node that is
 *             never told where a brain is cannot wait for one.
 *   running — read from a node that is up (`--node`, the loopback health
 *             port the startup script serves — reach it over an IAP tunnel
 *             or on the node itself; `get` refuses any other host). With no
 *             cognitive-lane process on that host's behalf the node must
 *             keep running passes (`qip_edge_work_passes_total` rises over
 *             `--wait-ms`) and must not be halted for a missing brain
 *             (`qip_edge_halted` is 0 for every source).
 *
 * The scenario `scenarios/independent-lane-deploy.json` runs the same two
 * running checks against a locally started node with no brain started, so the
 * property is proven without a deployment; this script is what the release
 * step runs once newyork-1 exists (decision 33.192). It reads, and changes
 * nothing. Exit 0 only when every check holds; a node that is unreachable or
 * does not expose the series fails, because a check that could not read its
 * subject has not held.
 */
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { get, parsePrometheus, sumSeries } from "./harness.mjs";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** The files that decide what a node is told: its configuration reads and the unit it is started from. */
export const NODE_CONFIG_FILES = [
  "backend/crates/apps/qip-edge-node/src/main.rs",
  "backend/crates/apps/qip-edge-node/src/pass.rs",
  "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl",
];

// A configuration key or address that names a cognitive-lane service. Bounded
// by non-alphanumerics (not \b: `_` is a word character, so `QIP_DEEPBRAIN_URL`
// has no boundary before `DEEPBRAIN`), case-insensitive: `fastbrain` / `deepbrain` in an env key, a URL or
// a host. A comment that explains the node does not depend on one would also
// match, so comment lines are dropped first.
const BRAIN = /(?<![A-Za-z0-9])(?:qip[-_])?(?:fast|deep)[-_]?brain(?![A-Za-z0-9])/i;

/** Lines of `text` that are not comments and name a brain. */
export function brainReferences(text) {
  return String(text)
    .split("\n")
    .map((line, index) => ({ line: index + 1, text: line }))
    .filter(({ text: t }) => !/^\s*(#|\/\/|\/\*|\*)/.test(t) && BRAIN.test(t));
}

export function judgeStatic(files) {
  return Object.entries(files).map(([path, text]) => {
    const hits = brainReferences(text);
    return hits.length === 0
      ? { name: `${path} names no fast or deep brain endpoint`, ok: true, detail: "no non-comment line mentions one" }
      : { name: `${path} names no fast or deep brain endpoint`, ok: false, detail: `line ${hits.map((h) => h.line).join(", ")}: ${hits[0].text.trim()}` };
  });
}

export function readNodeConfig(repo = REPO) {
  return Object.fromEntries(NODE_CONFIG_FILES.map((p) => [p, readFileSync(join(repo, p), "utf8")]));
}

/** Two reads of the node's own series `waitMs` apart, judged. */
export async function judgeRunning(node, { waitMs = 5000, fetchImpl = fetch, sleep = (ms) => new Promise((r) => setTimeout(r, ms)) } = {}) {
  const url = `${node.replace(/\/+$/, "")}/metrics`;
  const read = async () => {
    const response = await get(url, { fetchImpl });
    if (response.status !== 200) return { error: `${url} answered ${response.status || response.error}` };
    return { samples: parsePrometheus(response.body) };
  };
  const first = await read();
  if (first.error) return [{ name: "the node answers /metrics", ok: false, detail: first.error }];
  await sleep(waitMs);
  const second = await read();
  if (second.error) return [{ name: "the node answers /metrics", ok: false, detail: second.error }];
  const before = sumSeries(first.samples, "qip_edge_work_passes_total");
  const after = sumSeries(second.samples, "qip_edge_work_passes_total");
  const halted = sumSeries(second.samples, "qip_edge_halted");
  return [
    { name: "the node answers /metrics", ok: true, detail: url },
    before === null || after === null
      ? { name: "the node keeps running passes with no cognitive lane", ok: false, detail: "qip_edge_work_passes_total is not exposed" }
      : { name: "the node keeps running passes with no cognitive lane", ok: after > before, detail: `qip_edge_work_passes_total ${before} -> ${after} over ${waitMs} ms` },
    halted === null
      ? { name: "the node is not halted for a missing brain", ok: false, detail: "qip_edge_halted is not exposed" }
      : { name: "the node is not halted for a missing brain", ok: halted === 0, detail: `qip_edge_halted summed over its sources = ${halted}` },
  ];
}

export async function check({ node, waitMs, repo, fetchImpl, sleep } = {}) {
  const checks = [...judgeStatic(readNodeConfig(repo)), ...(await judgeRunning(node, { waitMs, fetchImpl, sleep }))];
  return { schema: "qip.post-deploy.node-independence/v1", node, held: checks.every((c) => c.ok), checks };
}

function parseArgs(argv) {
  const out = { waitMs: 5000 };
  for (let i = 0; i < argv.length; i += 1) {
    const [key, inline] = argv[i].split("=", 2);
    const value = inline ?? argv[(i += 1)];
    if (key === "--node") out.node = value;
    else if (key === "--wait-ms") out.waitMs = Number(value);
    else throw new Error(`unknown argument ${key}`);
  }
  if (!out.node) throw new Error("--node is required: the node's loopback health URL");
  if (!Number.isFinite(out.waitMs) || out.waitMs <= 0) throw new Error("--wait-ms must be a positive number");
  return out;
}

export async function main(argv) {
  const record = await check(parseArgs(argv));
  process.stdout.write(`${JSON.stringify(record, null, 2)}\n`);
  return record.held ? 0 : 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  main(process.argv.slice(2)).then((code) => { process.exitCode = code; }, (error) => {
    process.stderr.write(`node-independence: ${error.message}\n`);
    process.exitCode = 2;
  });
}
