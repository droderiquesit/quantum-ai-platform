#!/usr/bin/env node
/**
 * The ledger-of-record post-deploy check (R12-LEDGER-10041, 10163, 10179,
 * 8132, 8137): run once a person has applied the dev Spanner and qip-ledgerd
 * patches (docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-*.patch) and
 * the ledger machine has booted.
 *
 *   node scripts/game-day/ledger-spanner-check.mjs --project algorik-qip-dev \
 *     --environment dev --since 2026-12-20T00:00:00Z > record.json
 *
 * It reads; it changes nothing. Every question goes to `gcloud` or `bq`
 * under the caller's own credential, and each answer is judged by a pure
 * function below so the judgement is tested without a project. Five checks,
 * each one clause of a requirement, and the process exits non-zero unless
 * all five hold:
 *
 *   1. instance  — the ledger instance is ENTERPRISE_PLUS on nam3 and its
 *                  autoscaler is pinned at 1000 processing units both ways
 *                  (R12-LEDGER-8132, 8137; decision 33.121).
 *   2. isolation — the ledger database's IAM policy binds the ledger writer
 *                  and, in databaseUser alone, the deep brain's registry
 *                  account (R12-DATA-8014) and nobody else, and no BigQuery connection names it, so
 *                  no analytics workload reads the book of record directly
 *                  (R12-LEDGER-10041).
 *   3. committed — the ledger's table holds at least one row: a delivery
 *                  committed through the real instance (R12-LEDGER-10041,
 *                  10179).
 *   4. fenced    — the writer fence row exists, so the rows were written by
 *                  a process that claimed the ledger (ADR 0105).
 *   5. refused   — since `--since`, the ledger machine's log holds the
 *                  binary's own refusal sentence: the drill in
 *                  docs/ops/game-days/ledger-spanner.md points the machine at
 *                  a database it cannot reach once, and the ledger must
 *                  refuse to start rather than post anywhere else.
 *
 * Why a script and not a sentence in a runbook: the earlier record of this
 * row said "a refused start and a committed delivery, run after deploy", and
 * nothing said what either would look like, so nothing could fail. Each
 * check below names what it read and why it failed.
 */
import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";

/** The figures the record of decision 33.121 states, and nothing else. */
export const EXPECTED = Object.freeze({
  edition: "ENTERPRISE_PLUS",
  config: "nam3",
  processingUnits: 1000,
  table: "ledger_kv",
  // `qip-ledgerd/src/spanner.rs::KEY_WRITER`: the fence row, and the one
  // `meta/` row the committed count leaves out so a fence alone is not a
  // delivery.
  fenceKey: "meta/writer",
  database: "positions",
  // `qip-ledgerd/src/main.rs::refuse`, verbatim.
  refusal: "qip-ledgerd: refusing to start.",
});

/** Names derived from the environment exactly as modules/data and modules/ledgerd derive them. */
export function names(project, environment) {
  if (!/^[a-z][a-z0-9-]{4,28}[a-z0-9]$/.test(project ?? "")) {
    throw new Error(`--project must be a Google project id, got ${JSON.stringify(project)}`);
  }
  if (!["dev", "stage", "prod"].includes(environment)) {
    throw new Error(`--environment must be dev, stage or prod (a ledger is declared nowhere else), got ${JSON.stringify(environment)}`);
  }
  return {
    instance: `qip-${environment}-global`,
    database: EXPECTED.database,
    writer: `serviceAccount:qip-${environment}-ledgerd@${project}.iam.gserviceaccount.com`,
    // The deep brain, bound for its Source Manifest Registry table in this
    // database (R12-DATA-8014): the one other member the database admits, in
    // `roles/spanner.databaseUser` and no other role. `main.tf`'s
    // `ledger_writers` makes the binding and `fabric.tftest.hcl` holds it.
    registryWriter: `serviceAccount:qip-deepbrain-${environment}@${project}.iam.gserviceaccount.com`,
    machine: `qip-${environment}-ledgerd`,
  };
}

const pass = (check, detail) => ({ check, ok: true, detail });
const fail = (check, detail) => ({ check, ok: false, detail });

/** 1. `gcloud spanner instances describe --format=json`. */
export function judgeInstance(described) {
  const check = "instance";
  if (!described || typeof described !== "object") return fail(check, "no instance description was read");
  const edition = described.edition;
  const config = String(described.config ?? "");
  const limits = described.autoscalingConfig?.autoscalingLimits ?? {};
  const min = Number(limits.minProcessingUnits);
  const max = Number(limits.maxProcessingUnits);
  if (edition !== EXPECTED.edition) return fail(check, `edition is ${edition}, not ${EXPECTED.edition}`);
  if (!config.endsWith(`/instanceConfigs/${EXPECTED.config}`)) return fail(check, `config is ${config}, not the ${EXPECTED.config} multi-region`);
  if (min !== EXPECTED.processingUnits || max !== EXPECTED.processingUnits) {
    return fail(check, `autoscaling limits are ${min}..${max}; decision 33.121 fixes both at ${EXPECTED.processingUnits}`);
  }
  return pass(check, `${edition} on ${EXPECTED.config}, ${min}..${max} processing units`);
}

/**
 * 2. `gcloud spanner databases get-iam-policy --format=json` and
 * `bq ls --connection --format=json`. Every member of every binding must be
 * the writer, or the deep brain's registry account in `roles/spanner.databaseUser`
 * alone; a reader of any kind, or that account in any other role, is a workload
 * reading or administering the ledger directly. The registry account is admitted
 * and not required: its absence is not an isolation failure.
 */
export function judgeIsolation(policy, connections, { writer, registryWriter, project, instance, database }) {
  const check = "isolation";
  const bindings = Array.isArray(policy?.bindings) ? policy.bindings : [];
  const members = bindings.flatMap((b) => (Array.isArray(b.members) ? b.members.map((m) => ({ role: b.role, member: m })) : []));
  if (!members.some((m) => m.member === writer)) return fail(check, `the ledger writer ${writer} holds no role on the database, so it cannot have committed`);
  const admitted = (m) => m.member === writer || (m.member === registryWriter && m.role === "roles/spanner.databaseUser");
  const others = members.filter((m) => !admitted(m));
  if (others.length > 0) return fail(check, `the ledger database is also bound to ${others.map((m) => `${m.member} (${m.role})`).join(", ")}`);
  const path = `projects/${project}/instances/${instance}/databases/${database}`;
  const federated = (Array.isArray(connections) ? connections : []).filter((c) => JSON.stringify(c?.cloudSpanner ?? {}).includes(path));
  if (federated.length > 0) return fail(check, `a BigQuery connection reads the ledger database: ${federated.map((c) => c.name).join(", ")}`);
  return pass(check, `only ${writer} is bound, and no BigQuery connection names ${path}`);
}

/** Rows from `gcloud spanner databases execute-sql --format=json`, whose shape is {rows:[[...]]}. */
function firstCell(result) {
  const cell = result?.rows?.[0]?.[0];
  const n = Number(cell);
  return Number.isFinite(n) ? n : null;
}

/** 3. A delivery committed: the ledger's table holds a row besides its `meta/` rows. */
export function judgeCommitted(result) {
  const n = firstCell(result);
  if (n === null) return fail("committed", "the row count could not be read");
  return n > 0 ? pass("committed", `${n} row(s) in ${EXPECTED.table}`) : fail("committed", `${EXPECTED.table} is empty: nothing has been committed through the instance`);
}

/** 4. The writer fence the backend claims at start (ADR 0105). */
export function judgeFenced(result) {
  const n = firstCell(result);
  if (n === null) return fail("fenced", "the fence row could not be read");
  return n > 0 ? pass("fenced", "the writer fence row exists") : fail("fenced", "no writer fence row: whatever wrote the table did not claim the ledger");
}

/** 5. `gcloud logging read --format=json` entries from the ledger machine. */
export function judgeRefused(entries) {
  const lines = (Array.isArray(entries) ? entries : []).map((e) => String(e?.textPayload ?? e?.jsonPayload?.message ?? ""));
  const hit = lines.find((line) => line.includes(EXPECTED.refusal));
  return hit
    ? pass("refused", `the ledger refused to start: ${hit.slice(0, 200)}`)
    : fail("refused", `no "${EXPECTED.refusal}" line since --since: the unreachable-database drill was not run, or the ledger started anyway`);
}

/** The commands, as argument vectors, so a test can read exactly what would run. */
export function commands({ project, since }, n) {
  const sql = (statement) => ["gcloud", "spanner", "databases", "execute-sql", n.database, `--instance=${n.instance}`, `--project=${project}`, `--sql=${statement}`, "--format=json"];
  return {
    instance: ["gcloud", "spanner", "instances", "describe", n.instance, `--project=${project}`, "--format=json"],
    policy: ["gcloud", "spanner", "databases", "get-iam-policy", n.database, `--instance=${n.instance}`, `--project=${project}`, "--format=json"],
    connections: ["bq", "ls", "--connection", `--project_id=${project}`, "--location=us-east4", "--format=json"],
    committed: sql(`SELECT COUNT(*) FROM ${EXPECTED.table} WHERE NOT STARTS_WITH(k, 'meta/')`),
    fenced: sql(`SELECT COUNT(*) FROM ${EXPECTED.table} WHERE k = '${EXPECTED.fenceKey}'`),
    refused: [
      "gcloud", "logging", "read",
      `resource.type="gce_instance" AND labels."compute.googleapis.com/resource_name"="${n.machine}" AND timestamp>="${since}"`,
      `--project=${project}`, "--format=json", "--limit=1000",
    ],
  };
}

/** Run every check through `run(argv) -> parsed JSON`, and build the record. */
export function check({ project, environment, since }, run) {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/.test(since ?? "")) throw new Error("--since must be an RFC 3339 UTC instant such as 2026-12-20T00:00:00Z");
  const n = names(project, environment);
  const c = commands({ project, since }, n);
  const read = (key) => {
    try {
      return run(c[key]);
    } catch (error) {
      return { __error: String(error?.message ?? error) };
    }
  };
  const errored = (value) => value && typeof value === "object" && "__error" in value;
  const guard = (key, value, judge) => (errored(value) ? fail(key, `could not read: ${value.__error}`) : judge(value));
  const policy = read("policy");
  const connections = read("connections");
  const results = [
    guard("instance", read("instance"), judgeInstance),
    errored(policy) || errored(connections)
      ? fail("isolation", `could not read: ${(policy.__error ?? connections.__error)}`)
      : judgeIsolation(policy, connections, { ...n, project }),
    guard("committed", read("committed"), judgeCommitted),
    guard("fenced", read("fenced"), judgeFenced),
    guard("refused", read("refused"), judgeRefused),
  ];
  return {
    schema: "qip.post-deploy.ledger-spanner/v1",
    project,
    environment,
    since,
    held: results.every((r) => r.ok),
    checks: results,
  };
}

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i += 1) {
    const [key, inline] = argv[i].split("=", 2);
    const value = inline ?? argv[(i += 1)];
    if (key === "--project") out.project = value;
    else if (key === "--environment") out.environment = value;
    else if (key === "--since") out.since = value;
    else throw new Error(`unknown argument ${key}`);
  }
  return out;
}

export function main(argv, run = (args) => JSON.parse(execFileSync(args[0], args.slice(1), { encoding: "utf8", timeout: 60_000 }) || "null")) {
  const record = check(parseArgs(argv), run);
  process.stdout.write(`${JSON.stringify(record, null, 2)}\n`);
  return record.held ? 0 : 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`ledger-spanner-check: ${error.message}\n`);
    process.exitCode = 2;
  }
}
