#!/usr/bin/env node
/**
 * The dev commerce receipt's post-deploy check (R12-LEDGER-5018, decision
 * 33.467): after the desk's operations ride their own stream to the ledger, a
 * commerce receipt booked on the desk appears in the deployed ledger as a
 * PhysicalInventory movement into an inventory account, and the books close.
 *
 *   node scripts/game-day/ledger-receipt-check.mjs --trial-balance tb.json --postings postings.txt [--location <name>]
 *
 * Both files are what the ledger's read API answers, fetched under the
 * caller's own workload certificate:
 *
 *   curl ... https://<ledger>:8090/api/v1/ledger/trial-balance > tb.json
 *   curl ... "https://<ledger>:8090/api/v1/ledger/postings?account=inventory:<location>" > postings.txt
 *
 * It reads; it changes nothing. The postings body is the route's own text:
 * one `<offset> debit|credit <amount> <unit>` line per posting, or the
 * sentence `no postings found`.
 *
 * Three answers, and the first is not a failure: **UNMEASURED** (exit 0) when
 * the inventory account holds no posting yet, because no receipt has been
 * booked and a check that fails before the first receipt blames the pipeline
 * for the calendar; **held** (exit 0) when at least one inventory debit exists
 * (a receipt into the location) and every unit of the trial balance is zero;
 * **failed** (exit 1) when the trial balance does not close, when a posting
 * line cannot be read, or when the trial balance cannot be read at all. A
 * receipt with an unreadable trial balance is a failed check, not an
 * unmeasured one: the receipt is there and the books were not shown to close.
 */
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const SCHEMA = "qip.post-deploy.ledger-receipt/v1";

/** A decimal string as an integer count of 1e-18 units, or null. */
export function scaled(text) {
  if (typeof text !== "string" || !/^-?\d+(\.\d+)?$/.test(text)) return null;
  const negative = text.startsWith("-");
  const [whole, fraction = ""] = text.replace("-", "").split(".");
  if (fraction.length > 18) return null;
  const value = BigInt(whole) * 10n ** 18n + BigInt(fraction.padEnd(18, "0"));
  return negative ? -value : value;
}

/** The postings text as rows, or `{ error }` for a line that is not a posting. */
export function parsePostings(text) {
  const body = String(text ?? "").trim();
  if (body === "" || body === "no postings found") return { rows: [] };
  const rows = [];
  for (const line of body.split("\n")) {
    const match = line.trim().match(/^(\d+) (debit|credit) (-?\d+(?:\.\d+)?) (\S+)$/);
    if (!match || scaled(match[3]) === null) return { error: `not a posting line: ${JSON.stringify(line)}` };
    rows.push({ offset: Number(match[1]), side: match[2], amount: match[3], unit: match[4] });
  }
  return { rows };
}

/** The record for a trial balance (an object of unit to decimal text) and postings text. */
export function check(trialBalance, postingsText) {
  const base = { schema: SCHEMA };
  const parsed = parsePostings(postingsText);
  if (parsed.error) return { ...base, kind: "malformed", held: false, problems: [parsed.error] };
  const debits = parsed.rows.filter((row) => row.side === "debit" && scaled(row.amount) > 0n);
  if (debits.length === 0) {
    return { ...base, kind: "unmeasured", held: false, receipts: 0, problems: ["no receipt has been booked into the inventory account yet; UNMEASURED, not failed"] };
  }
  if (trialBalance === null || typeof trialBalance !== "object" || Array.isArray(trialBalance) || Object.keys(trialBalance).length === 0) {
    return { ...base, kind: "malformed", held: false, receipts: debits.length, problems: ["the trial balance could not be read or is empty, so the books were not shown to close"] };
  }
  const open = Object.entries(trialBalance).filter(([, total]) => scaled(String(total)) !== 0n);
  if (open.length > 0) {
    return { ...base, kind: "books-open", held: false, receipts: debits.length, problems: open.map(([unit, total]) => `${unit} does not close: ${total}`) };
  }
  return { ...base, kind: "held", held: true, receipts: debits.length, units: Object.keys(trialBalance).length, problems: [] };
}

export function main(argv, read = (path) => readFileSync(path, "utf8")) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const [key, inline] = argv[i].split("=", 2);
    const value = inline ?? argv[(i += 1)];
    if (key === "--trial-balance") args.trialBalance = value;
    else if (key === "--postings") args.postings = value;
    else if (key === "--location") args.location = value;
    else throw new Error(`unknown argument ${key}`);
  }
  if (!args.trialBalance || !args.postings) throw new Error("--trial-balance <file> and --postings <file> are required");
  let trial = null;
  try {
    trial = JSON.parse(read(args.trialBalance));
  } catch {
    trial = null;
  }
  const record = check(trial, read(args.postings));
  if (args.location) record.location = args.location;
  process.stdout.write(`${JSON.stringify(record, null, 2)}\n`);
  return record.held || record.kind === "unmeasured" ? 0 : 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`ledger-receipt-check: ${error.message}\n`);
    process.exitCode = 2;
  }
}
