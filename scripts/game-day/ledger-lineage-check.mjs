#!/usr/bin/env node
/**
 * The deployed ledger's lineage post-deploy check (R12-LEDGER-5014, decisions
 * 33.442 and 33.453): run after a person has applied the ledger patches, the
 * execution-node enable patch and a node deploy, and the ledger has booked at
 * least one fill.
 *
 *   node scripts/game-day/ledger-lineage-check.mjs --events fill-events.json [--journal entries.json [--qip <path to qip>]]
 *
 * `fill-events.json` is the body of the ledger's read API route
 * `GET /api/v1/ledger/fill-events` (qip-ledgerd, patch
 * `wave1204-B135-R12-LEDGER-5014-fill-events-route.patch`), fetched under the
 * caller's own workload certificate:
 *
 *   curl --cacert trust.pem --cert client.pem --key client.key \
 *     https://<ledger>:8090/api/v1/ledger/fill-events > fill-events.json
 *
 * It reads; it changes nothing, and it writes the record to stdout.
 *
 * **Where fills come from.** Only an execution node produces a fill the
 * ledger can book, so this claim needs `execution_nodes_enabled`: the release
 * acts are the execution-node enable patch and a node deploy. A configuration
 * with no node has no producer, and the check says so in a record of its own
 * rather than passing or reporting a malformed event.
 *
 * **Two walks.** Without `--journal` only the ledger-only walk runs: for every
 * event the lineage keys the full walk joins on are present and well-formed,
 * the postings balance in every unit, and the settlement state is stated; the
 * record says `walk: "ledger-only"` and `full_walk: "not run"`. With
 * `--journal`, the full walk runs: this script spawns `qip ledger-lineage
 * --journal <entries.json> --events <events.json>` and takes its exit code.
 *
 * **Exit 3 needs the node to have had an input (decision 33.497).** A ledger
 * with no fills is a failed release only if the node had a signal to trade on;
 * a node that raised none has nothing for the ledger to book, and the check
 * cannot tell that from a broken pipe. So on an empty export the check reads
 * the node's own `/metrics` (over IAP SSH with `--node/--zone/--project` and
 * `--health-port`, default 8080, the execution node's `health_port`; or from a
 * captured copy with `--node-metrics <file>`), sums
 * `qip_edge_signals_raised_total` across every kind, and exits 3 only when
 * that sum is above zero. Zero or absent signals, or no node named, is
 * UNMEASURED: the record says so and the exit is 0, because a check that fails
 * on a measurement it could not take blames the pipeline for the weather. But
 * when `--node` IS given and the node cannot be read over SSH (a wrong port, an
 * unreachable node, a refused tunnel) the exit is 1 with its own record: a
 * check told where to look that cannot look has not measured anything, and
 * passing it would let a wrong port stand for a quiet node. A
 * `--node-env` copy is not the input: it names a plan, not a signal.
 *
 * Exit codes: 0 held, or unmeasured; 1 an event is malformed, the body is not
 * fill events, the full walk failed, or a named node could not be read; 2 usage; 3 the node raised signals and
 * the ledger booked no fills, distinct from every malformed case.
 */
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

/** A decimal string as an integer count of 1e-18 units, or null if it is not a plain decimal. */
export function scaled(text) {
  if (typeof text !== "string" || !/^-?\d+(\.\d+)?$/.test(text)) return null;
  const negative = text.startsWith("-");
  const [whole, fraction = ""] = text.replace("-", "").split(".");
  if (fraction.length > 18) return null;
  const value = BigInt(whole) * 10n ** 18n + BigInt(fraction.padEnd(18, "0"));
  return negative ? -value : value;
}

/** One event's findings: an array of strings, empty when the event passes. */
export function judgeEvent(event, index) {
  const at = `event ${index}`;
  const problems = [];
  const source = event?.source;
  if (!source || typeof source !== "object") return [`${at}: no source, so nothing to walk back from`];
  if (typeof source.cell !== "string" || source.cell === "") problems.push(`${at}: source.cell is empty`);
  if (!Number.isInteger(source.session)) problems.push(`${at}: source.session is not a number`);
  if (!Number.isInteger(source.journal_sequence) || source.journal_sequence < 0) problems.push(`${at}: source.journal_sequence is not a sequence`);
  if (typeof source.journal_digest !== "string" || !/^[0-9a-f]{64}$/.test(source.journal_digest)) problems.push(`${at}: source.journal_digest is not a sha-256 digest`);
  if (typeof source.order_id !== "string" || source.order_id.trim() === "") problems.push(`${at}: source.order_id is empty, so the walk fails at its first hop`);
  const postings = event?.postings;
  if (!Array.isArray(postings) || postings.length === 0) {
    problems.push(`${at}: no postings`);
  } else {
    const net = new Map();
    for (const [n, posting] of postings.entries()) {
      const amount = scaled(posting?.amount);
      const direction = String(posting?.direction ?? "").toLowerCase();
      if (amount === null || !["debit", "credit"].includes(direction) || typeof posting?.unit !== "string" || posting.unit === "") {
        problems.push(`${at}: posting ${n} is malformed`);
        continue;
      }
      net.set(posting.unit, (net.get(posting.unit) ?? 0n) + (direction === "debit" ? amount : -amount));
    }
    for (const [unit, value] of net) if (value !== 0n) problems.push(`${at}: ${unit} postings do not balance`);
  }
  // Schema 1 events carry no state; schema 2 fill events do. Absent is read as
  // immediate by the ledger, so it is not a failure here, but a state that is
  // present must be one the ledger writes.
  const state = event?.settlement_state;
  if (state !== undefined && state !== null) {
    const kind = typeof state === "string" ? state : Object.keys(state)[0];
    if (!["immediate", "in_settlement", "settled"].includes(kind)) problems.push(`${at}: settlement_state ${JSON.stringify(state)} is not one the ledger writes`);
  }
  return problems;
}

const SCHEMA = "qip.post-deploy.ledger-lineage/v1";
export const SIGNALS_SERIES = "qip_edge_signals_raised_total";

/**
 * The sum of \`qip_edge_signals_raised_total\` across every label set in a
 * Prometheus exposition, or null when the series is absent or the text is not
 * an exposition (so "zero signals" and "could not read" stay different facts).
 */
export function signalsRaised(text) {
  if (typeof text !== "string" || text.trim() === "") return null;
  let seen = false;
  let total = 0;
  for (const line of text.split("\n")) {
    if (line.startsWith("#")) continue;
    const match = line.match(/^qip_edge_signals_raised_total(?:\{[^}]*\})?\s+([0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?)\s*$/);
    if (!match) continue;
    seen = true;
    total += Number(match[1]);
  }
  return seen ? total : null;
}

/**
 * The port `qip-edge-node` serves `/metrics` on: the execution-node module's
 * `health_port` default (`variables.tf`, which the unit's `QIP_HEALTH_PORT`
 * is rendered from). A spec test reads the variable and holds the two equal;
 * this was 9094 until the check read nothing on a real node and passed.
 */
export const DEFAULT_HEALTH_PORT = 8080;

/** The node's own /metrics over IAP SSH, or null when it could not be read. */
export function readNodeMetrics({ node, zone, project, port = DEFAULT_HEALTH_PORT }, spawn = spawnSync) {
  const result = spawn(
    "gcloud",
    ["compute", "ssh", node, "--zone", zone, "--project", project, "--tunnel-through-iap", "--command", `curl -sf --max-time 10 http://127.0.0.1:${port}/metrics`],
    { encoding: "utf8", timeout: 60000 },
  );
  if (result.error || result.status !== 0) return null;
  return result.stdout ?? null;
}
export const EXIT_NO_FILLS = 3;

/** The record for an exported array. */
export function check(events) {
  if (!Array.isArray(events)) return { schema: SCHEMA, kind: "malformed", held: false, walk: "ledger-only", events: 0, problems: ["the export is not a JSON array of events"] };
  if (events.length === 0) {
    return { schema: SCHEMA, kind: "no-fills-booked", held: false, walk: "ledger-only", events: 0, problems: ["ledger booked no fills: no producer on this configuration (a fill needs an execution node: enable execution nodes and deploy one)"] };
  }
  const problems = events.flatMap(judgeEvent);
  return {
    schema: SCHEMA,
    kind: problems.length === 0 ? "held" : "malformed",
    held: problems.length === 0,
    walk: "ledger-only",
    full_walk: "not run",
    events: events.length,
    orders: [...new Set(events.map((e) => e?.source?.order_id).filter(Boolean))].length,
    problems,
  };
}

/** Run the full walk through `qip ledger-lineage`; its exit code decides. */
export function fullWalk(qip, journal, events, spawn = spawnSync) {
  const result = spawn(qip, ["ledger-lineage", "--journal", journal, "--events", events], { encoding: "utf8" });
  return { status: result.status ?? 1, error: result.error ? String(result.error.message ?? result.error) : null, output: `${result.stdout ?? ""}${result.stderr ?? ""}`.trim() };
}

export function main(argv, read = (path) => readFileSync(path, "utf8"), spawn = spawnSync) {
  const args = { qip: "qip" };
  for (let i = 0; i < argv.length; i += 1) {
    const [key, inline] = argv[i].split("=", 2);
    const value = inline ?? argv[(i += 1)];
    if (key === "--events") args.events = value;
    else if (key === "--journal") args.journal = value;
    else if (key === "--qip") args.qip = value;
    else if (key === "--node-metrics") args.nodeMetrics = value;
    else if (key === "--node") args.node = value;
    else if (key === "--zone") args.zone = value;
    else if (key === "--project") args.project = value;
    else if (key === "--health-port") args.port = Number(value);
    else throw new Error(`unknown argument ${key}`);
  }
  if (!args.events) throw new Error("--events <fill-events.json> is required");
  const record = check(JSON.parse(read(args.events)));
  let code = record.held ? 0 : record.kind === "no-fills-booked" ? EXIT_NO_FILLS : 1;
  if (record.kind === "no-fills-booked") {
    // Decision 33.497: no fills fail the release only if the node had a signal.
    let text = null;
    let sshPort;
    if (args.nodeMetrics) {
      try {
        text = read(args.nodeMetrics);
      } catch {
        text = null;
      }
    } else if (args.node) {
      if (!args.zone || !args.project) throw new Error("--node needs --zone and --project");
      sshPort = Number.isInteger(args.port) && args.port > 0 && args.port <= 65535 ? args.port : args.port === undefined ? DEFAULT_HEALTH_PORT : NaN;
      if (Number.isNaN(sshPort)) throw new Error("--health-port is not a port");
      text = readNodeMetrics({ node: args.node, zone: args.zone, project: args.project, port: sshPort }, spawn);
    }
    const signals = signalsRaised(text);
    record.node_input = {
      signals_raised: signals,
      source: args.nodeMetrics ? "captured /metrics" : args.node ? "IAP SSH /metrics" : "none given",
      ...(args.node && !args.nodeMetrics ? { node: args.node, port: sshPort } : {}),
    };
    if (args.node && !args.nodeMetrics && text === null) {
      record.kind = "node-unreachable";
      record.problems = [`the ledger booked no fills and the node ${args.node} could not be read over IAP SSH at port ${sshPort}; a wrong port or an unreachable node is a failure, not UNMEASURED`];
      code = 1;
    } else if (!(signals > 0)) {
      record.kind = "unmeasured";
      record.problems = [`the ledger booked no fills and the node's input could not be shown (signals raised: ${signals === null ? "unreadable" : signals}); UNMEASURED, not failed`];
      code = 0;
    }
  }
  if (record.held && args.journal) {
    const walk = fullWalk(args.qip, args.journal, args.events, spawn);
    record.walk = "full";
    record.full_walk = { exit: walk.status, output: walk.output, ...(walk.error ? { error: walk.error } : {}) };
    if (walk.status !== 0) {
      record.held = false;
      record.kind = "full-walk-failed";
      record.problems.push(`qip ledger-lineage exited ${walk.status}`);
      code = 1;
    }
  }
  process.stdout.write(`${JSON.stringify(record, null, 2)}\n`);
  return code;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`ledger-lineage-check: ${error.message}\n`);
    process.exitCode = 2;
  }
}
