#!/usr/bin/env node
/**
 * The ambient-storm game day (R12-COVERAGE-7184): ambient cognition must not
 * starve the reflex, risk, ledger or custody paths.
 *
 *   node scripts/game-day/ambient-storm.mjs --deepbrain http://127.0.0.1:8081 \
 *     --node http://127.0.0.1:8082 --ledger http://127.0.0.1:8083 [--window-ms 600000]
 *
 * Each target is a loopback address — the deployed service reached through
 * `gcloud run services proxy` (deepbrain) or an IAP tunnel (the node and the
 * ledger machine), because `harness.mjs`'s `get` refuses any other host and a
 * drill that could call somewhere nobody chose is not one to ship. It reads
 * each target's `/metrics` twice, `--window-ms` apart, and judges the window:
 *
 *   storm    — the deep brain's `qip_ambient_attention_total` rose by at least
 *              `min_delta`. A window with no ambient work proves nothing about
 *              starving anything, so it fails rather than passing quietly.
 *   reflex   — passes ran in the window (the decision-latency count rose),
 *              at least `quantile` of them finished within `bound_ms`, and the
 *              node is not halted.
 *   ledger   — commits happened in the window and at least `quantile` of them
 *              finished within `bound_ms`.
 *
 * The bounds are `ambient-storm-bounds.json`, which a qip-acceptance test
 * holds equal to the committed critical-path objectives. An unreachable
 * target, a series that is not exposed and a histogram with no bucket at or
 * under the bound each fail; none reads as "fine". Fractions are taken from
 * the largest bucket not above the bound, so a histogram too coarse to show
 * the bound is refused rather than flattered.
 *
 * What it does not do: it posts nothing. The deep brain has no door an
 * external caller can push ambient events through, so the storm is the one
 * its own sweep produces (every QIP_CYCLE_INTERVAL_SECONDS); size the window
 * to cover at least one sweep. Exit 0 only when every check holds.
 */
import { readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { get, parsePrometheus, sumSeries } from "./harness.mjs";

export const BOUNDS_PATH = fileURLToPath(new URL("./ambient-storm-bounds.json", import.meta.url));
export const loadBounds = (path = BOUNDS_PATH) => JSON.parse(readFileSync(path, "utf8"));

/** `{ count, atOrUnder }` for one histogram: the cumulative count at the largest `le` not above `bound`. */
export function histogramWithin(samples, name, bound) {
  const count = sumSeries(samples, `${name}_count`);
  if (count === null) return null;
  const byLe = new Map();
  for (const s of samples) {
    if (s.name !== `${name}_bucket`) continue;
    const le = s.labels.le === "+Inf" ? Infinity : Number(s.labels.le);
    byLe.set(le, (byLe.get(le) ?? 0) + s.value);
  }
  const usable = [...byLe.keys()].filter((le) => Number.isFinite(le) && le <= bound).sort((a, b) => b - a);
  return { count, atOrUnder: usable.length === 0 ? null : byLe.get(usable[0]), le: usable[0] ?? null };
}

async function read(url) {
  const response = await get(`${url.replace(/\/+$/, "")}/metrics`);
  if (response.status !== 200) return { error: `${url}/metrics answered ${response.status || response.error}` };
  return { samples: parsePrometheus(response.body) };
}

function judgeLatency(label, before, after, spec) {
  const a = histogramWithin(before, spec.series, spec.bound_ms);
  const b = histogramWithin(after, spec.series, spec.bound_ms);
  if (a === null || b === null) return { name: `${label} ${spec.series} is exposed`, ok: false, detail: `${spec.series} is not exposed` };
  const total = b.count - a.count;
  if (!(total > 0)) return { name: `${label} ran work in the window`, ok: false, detail: `${spec.series}_count ${a.count} -> ${b.count}` };
  if (b.atOrUnder === null || a.atOrUnder === null) {
    return { name: `${label} histogram resolves ${spec.bound_ms} ms`, ok: false, detail: `no bucket at or below ${spec.bound_ms} ms, so the bound cannot be read` };
  }
  const within = (b.atOrUnder - a.atOrUnder) / total;
  return {
    name: `${label}: p${spec.quantile * 100} within ${spec.bound_ms} ms`,
    ok: within >= spec.quantile,
    detail: `${(within * 100).toFixed(3)}% of ${total} observations at or under le=${b.le}, need ${(spec.quantile * 100).toFixed(1)}%`,
  };
}

/** Judge one window from two reads of each target. Pure, so the judgement is tested without a deployment. */
export function judgeWindow(bounds, before, after) {
  const checks = [];
  const stormBefore = sumSeries(before.deepbrain, bounds.storm.series);
  const stormAfter = sumSeries(after.deepbrain, bounds.storm.series);
  checks.push(
    stormBefore === null || stormAfter === null
      ? { name: "an ambient storm ran", ok: false, detail: `${bounds.storm.series} is not exposed by the deep brain` }
      : { name: "an ambient storm ran", ok: stormAfter - stormBefore >= bounds.storm.min_delta, detail: `${bounds.storm.series} ${stormBefore} -> ${stormAfter}, need a rise of ${bounds.storm.min_delta}` },
  );
  checks.push(judgeLatency("the reflex", before.node, after.node, bounds.reflex));
  const halted = sumSeries(after.node, bounds.reflex.halted_series);
  checks.push(
    halted === null
      ? { name: "the node is not halted", ok: false, detail: `${bounds.reflex.halted_series} is not exposed` }
      : { name: "the node is not halted", ok: halted === 0, detail: `${bounds.reflex.halted_series} = ${halted}` },
  );
  checks.push(judgeLatency("the ledger", before.ledger, after.ledger, bounds.ledger));
  return checks;
}

export async function run({ deepbrain, node, ledger, windowMs, bounds = loadBounds(), sleep = (ms) => new Promise((r) => setTimeout(r, ms)) }) {
  const targets = { deepbrain, node, ledger };
  const readAll = async () => Object.fromEntries(await Promise.all(Object.entries(targets).map(async ([k, url]) => [k, await read(url)])));
  const first = await readAll();
  const unreadable = Object.entries(first).filter(([, v]) => v.error);
  if (unreadable.length) return { held: false, checks: unreadable.map(([k, v]) => ({ name: `${k} answers /metrics`, ok: false, detail: v.error })) };
  await sleep(windowMs);
  const second = await readAll();
  const gone = Object.entries(second).filter(([, v]) => v.error);
  if (gone.length) return { held: false, checks: gone.map(([k, v]) => ({ name: `${k} answers /metrics`, ok: false, detail: v.error })) };
  const pick = (r) => Object.fromEntries(Object.entries(r).map(([k, v]) => [k, v.samples]));
  const checks = judgeWindow(bounds, pick(first), pick(second));
  return { schema: "qip.game-day.ambient-storm/v1", windowMs, held: checks.every((c) => c.ok), checks };
}

function parseArgs(argv) {
  const out = { windowMs: 600_000 };
  for (let i = 0; i < argv.length; i += 1) {
    const [key, inline] = argv[i].split("=", 2);
    const value = inline ?? argv[(i += 1)];
    if (key === "--deepbrain") out.deepbrain = value;
    else if (key === "--node") out.node = value;
    else if (key === "--ledger") out.ledger = value;
    else if (key === "--window-ms") out.windowMs = Number(value);
    else throw new Error(`unknown argument ${key}`);
  }
  for (const k of ["deepbrain", "node", "ledger"]) if (!out[k]) throw new Error(`--${k} is required: a loopback address for that service's /metrics`);
  if (!Number.isFinite(out.windowMs) || out.windowMs <= 0) throw new Error("--window-ms must be a positive number");
  return out;
}

export async function main(argv) {
  const record = await run(parseArgs(argv));
  process.stdout.write(`${JSON.stringify(record, null, 2)}\n`);
  return record.held ? 0 : 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  main(process.argv.slice(2)).then((code) => { process.exitCode = code; }, (error) => {
    process.stderr.write(`ambient-storm: ${error.message}\n`);
    process.exitCode = 2;
  });
}
