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
 * Exit codes: 0 held; 1 an event is malformed, the body is not fill events, or
 * the full walk failed; 2 usage; 3 the ledger booked no fills (no producer on
 * this configuration), distinct from every malformed case.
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
    else throw new Error(`unknown argument ${key}`);
  }
  if (!args.events) throw new Error("--events <fill-events.json> is required");
  const record = check(JSON.parse(read(args.events)));
  let code = record.held ? 0 : record.kind === "no-fills-booked" ? EXIT_NO_FILLS : 1;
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
