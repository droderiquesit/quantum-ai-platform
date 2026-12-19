#!/usr/bin/env node
/**
 * The deployed ledger's lineage post-deploy check (R12-LEDGER-5014, decision
 * 33.442): run after a person has applied the ledger patches and the ledger
 * machine has booked at least one fill.
 *
 *   node scripts/game-day/ledger-lineage-check.mjs --events fill-events.json [--journal entries.json]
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
 * **The ledger-only walk.** A dev configuration with no execution node has no
 * spooled journal, so the full walk (`qip ledger-lineage`, which joins the
 * ledger event to the cell's journal and recovers the originating intent)
 * cannot run there. The ledger-only walk is what can be proved from the
 * ledger's own record: for every event, the lineage keys the full walk will
 * join on are present and well-formed (the cell, the session, the journal
 * sequence and digest, a non-empty order id), the postings balance in every
 * unit, and the settlement state is stated. It is stated as such in the
 * record: `walk: "ledger-only"`, and `full_walk` is `not run` unless
 * `--journal` is given, in which case this script prints the `qip
 * ledger-lineage` command that completes the walk and does not run it.
 *
 * Exit 0 only when the export is non-empty and every event passes. An empty
 * export fails: a ledger that booked nothing has nothing to explain, and
 * "no event failed" over zero events would be a pass for the wrong reason.
 */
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

/** The record for an exported array. */
export function check(events, { journalGiven = false } = {}) {
  if (!Array.isArray(events)) return { schema: "qip.post-deploy.ledger-lineage/v1", held: false, walk: "ledger-only", events: 0, problems: ["the export is not a JSON array of events"] };
  const problems = events.length === 0 ? ["the export holds no events: a ledger that booked nothing has nothing to explain"] : events.flatMap(judgeEvent);
  return {
    schema: "qip.post-deploy.ledger-lineage/v1",
    held: problems.length === 0,
    walk: "ledger-only",
    full_walk: journalGiven ? "run `qip ledger-lineage --journal <entries.json> --events <events.json>`; it is the exit code that decides" : "not run (no journal: a node-less dev config has no spool)",
    events: events.length,
    orders: [...new Set(events.map((e) => e?.source?.order_id).filter(Boolean))].length,
    problems,
  };
}

export function main(argv, read = (path) => readFileSync(path, "utf8")) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const [key, inline] = argv[i].split("=", 2);
    const value = inline ?? argv[(i += 1)];
    if (key === "--events") args.events = value;
    else if (key === "--journal") args.journal = value;
    else throw new Error(`unknown argument ${key}`);
  }
  if (!args.events) throw new Error("--events <fill-events.json> is required");
  const record = check(JSON.parse(read(args.events)), { journalGiven: Boolean(args.journal) });
  process.stdout.write(`${JSON.stringify(record, null, 2)}\n`);
  return record.held ? 0 : 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`ledger-lineage-check: ${error.message}\n`);
    process.exitCode = 2;
  }
}
