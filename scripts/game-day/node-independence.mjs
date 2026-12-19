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
 *             edge node's own configuration surface (every Rust file under its `src/` tree and its
 *             `Cargo.toml`) nor the unit its startup script renders names an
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
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { get, parsePrometheus, sumSeries } from "./harness.mjs";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");

const NODE_CRATE = "backend/crates/apps/qip-edge-node";

/** The fixed files that decide what a node is told: its manifest and the unit it is started from. */
export const NODE_FIXED_FILES = [
  `${NODE_CRATE}/Cargo.toml`,
  "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl",
];

/** Every `.rs` file under the node's `src/`, recursively, as repo-relative paths. A scan of
 * three files (main.rs, pass.rs and the unit) let a brain URL read in `mesh.rs` or a
 * dependency in `Cargo.toml` through; the node has about forty modules. */
export function nodeSourceFiles(repo = REPO, dir = `${NODE_CRATE}/src`) {
  return readdirSync(join(repo, dir), { withFileTypes: true })
    .flatMap((entry) =>
      entry.isDirectory()
        ? nodeSourceFiles(repo, `${dir}/${entry.name}`)
        : entry.name.endsWith(".rs") ? [`${dir}/${entry.name}`] : [])
    .sort();
}

export function nodeConfigFiles(repo = REPO) {
  return [...nodeSourceFiles(repo), ...NODE_FIXED_FILES];
}

// A configuration key or address that names a cognitive-lane service. Bounded
// by non-alphanumerics (not \b: `_` is a word character, so `QIP_DEEPBRAIN_URL`
// has no boundary before `DEEPBRAIN`), case-insensitive: `fastbrain` / `deepbrain` in an env key, a URL or
// a host. A comment that explains the node does not depend on one would also
// match, so comment lines are dropped first.
const TOKENS = JSON.parse(readFileSync(join(REPO, "scripts/game-day/node-independence-tokens.json"), "utf8"));
const escape = (t) => t.replace(/[.*+?^${}()|[\]\\-]/g, "\\$&");
const any = (list) => list.map(escape).join("|");

// The tokens come from node-independence-tokens.json, which the Rust suite reads too.
// `brain_names` are whole tokens (bounded by non-alphanumerics, `_` and `-` count as
// boundaries), so `QIP_DEEPBRAIN_URL` and `qip-fastbrain` match and `a_deepbrainish_word` does not.
const BRAIN = new RegExp(`(?<![A-Za-z0-9])(?:${any(TOKENS.brain_names)})(?![A-Za-z0-9])`, "i");

// An alias that names the cognitive lane without saying fastbrain or deepbrain
// (`QIP_COGNITION_URL`, `QIP_SLOW_LANE_ADDR`, `QIP_BRAIN_URL`, `brain-host:8080`). The BRAIN
// pattern alone let such a key through, and a node told where the cognitive lane is can wait for it.
const ALIAS = new RegExp(
  `${any(TOKENS.alias_substrings)}|(?<![A-Za-z0-9])(?:${any(TOKENS.alias_whole_tokens)})(?![A-Za-z0-9])|(?<![A-Za-z0-9])(?:${any(TOKENS.alias_left_bounded_prefixes)})`,
  "i",
);

/**
 * The code of each line of `text` with its comments removed, as a lexer sees it,
 * mirroring `code_lines` in independent_lane_deploy.rs: `//` tails are cut (not
 * the `//` of `http://` nor one inside a string), block-comment spans are cut
 * wherever they sit and nest, code after a closing star-slash is kept, and a
 * leading `*` is a comment only inside an open block comment. A line left with
 * nothing, or starting `#`, is dropped. The line-start regex this replaces hid
 * any line that merely began like a comment: a block comment followed by a QIP_BRAIN_URL literal
 * and a dereference `*slot = "http://qip-deepbrain:8080";` passed unseen.
 * Returns [{ line, text }] with 1-based line numbers of the original text.
 */
export function codeLines(text, mode = "rust") {
  let depth = 0;
  let state = "code"; // "code" | "str" | { raw: hashes }: strings continue onto the next line
  const out = [];
  String(text).split("\n").forEach((raw, index) => {
    if (mode === "hash") {
      // Shell, TOML and tftpl: only a `#` line is a comment and nothing opens a block comment,
      // so a glob like `chmod 0444 /etc/qip/*` cannot hide the lines after it.
      const t = raw.trim();
      if (t !== "" && !t.startsWith("#")) out.push({ line: index + 1, text: raw });
      return;
    }
    const c = [...raw];
    let res = "";
    for (let i = 0; i < c.length; ) {
      const next = c[i + 1];
      if (depth > 0) {
        if (c[i] === "/" && next === "*") { depth += 1; i += 2; }
        else if (c[i] === "*" && next === "/") { depth -= 1; i += 2; }
        else i += 1;
        continue;
      }
      if (state === "str") {
        res += c[i];
        if (c[i] === "\\" && i + 1 < c.length) { res += c[i + 1]; i += 2; continue; }
        if (c[i] === '"') state = "code";
        i += 1;
        continue;
      }
      if (typeof state === "object") {
        res += c[i];
        if (c[i] === '"' && [...Array(state.raw).keys()].every((k) => c[i + 1 + k] === "#")) {
          res += "#".repeat(state.raw);
          i += 1 + state.raw;
          state = "code";
        } else i += 1;
        continue;
      }
      if (c[i] === "r" && (i === 0 || !/[A-Za-z0-9_]/.test(c[i - 1]))) {
        let j = i + 1;
        while (c[j] === "#") j += 1;
        if (c[j] === '"') { res += c.slice(i, j + 1).join(""); state = { raw: j - i - 1 }; i = j + 1; continue; }
      }
      if (c[i] === '"') { state = "str"; res += '"'; i += 1; }
      else if (c[i] === "'" && next !== undefined && next !== "\\" && c[i + 2] === "'") { res += c.slice(i, i + 3).join(""); i += 3; }
      else if (c[i] === "'" && next === "\\") {
        let end = -1;
        for (let k = i + 3; k < Math.min(i + 8, c.length); k += 1) if (c[k] === "'") { end = k; break; }
        if (end < 0) { res += c[i]; i += 1; } else { res += c.slice(i, end + 1).join(""); i = end + 1; }
      }
      else if (c[i] === "/" && next === "/" && (i === 0 || c[i - 1] !== ":")) break;
      else if (c[i] === "/" && next === "*") { depth = 1; i += 2; }
      else { res += c[i]; i += 1; }
    }
    const t = res.trim();
    // In Rust a leading `#` is an attribute, not a comment; comments were cut
    // above, so the line is kept whole.
    if (t !== "") out.push({ line: index + 1, text: res });
  });
  return out;
}

/** How a file's comments are read: Rust has block comments and `//`; the unit and Cargo.toml have `#` only. */
export const modeFor = (path) => (String(path).endsWith(".rs") ? "rust" : "hash");

/** Lines of `text` that are not comments and name a brain. */
export function brainReferences(text, mode = "rust") {
  return codeLines(text, mode).filter(({ text: t }) => BRAIN.test(t) || ALIAS.test(t));
}

/**
 * The joined view of a Rust file (reader r92), mirroring `joined_view` in
 * independent_lane_deploy.rs: comment-free code with string backslash
 * continuations joined (the backslash and the next line's leading whitespace
 * dropped), then double quotes, commas, whitespace and `concat!(` stripped, so
 * a name split as `concat!("QIP_DEEP", "BRAIN_URL")` or across a line
 * continuation meets itself. The per-line scan cannot see such a name.
 * Chosen over refusing concat!/stringify!/format! because it needs no
 * judgement about which macros build a name and flags nothing in the current
 * node sources. Whole-token `brain` stays per-line only: no boundary survives
 * the stripping.
 */
export function joinedView(text) {
  const code = codeLines(text, "rust").map((l) => l.text).join("\n");
  return code
    .replace(/\\\n\s*/g, "")
    .replaceAll("concat!(", "")
    .replace(/[\s",]/g, "")
    .toLowerCase();
}

const JOINED = [...TOKENS.brain_names, ...TOKENS.alias_substrings, ...TOKENS.alias_left_bounded_prefixes]
  .map((t) => t.toLowerCase());

/** Token-list entries found in the joined view of a Rust file. */
export function joinedReferences(text) {
  const view = joinedView(text);
  return JOINED.filter((t) => view.includes(t));
}

export function judgeStatic(files) {
  return Object.entries(files).map(([path, text]) => {
    const hits = brainReferences(text, modeFor(path));
    const name = `${path} names no fast or deep brain endpoint`;
    if (hits.length > 0) return { name, ok: false, detail: `line ${hits.map((h) => h.line).join(", ")}: ${hits[0].text.trim()}` };
    const joined = modeFor(path) === "rust" ? joinedReferences(text) : [];
    if (joined.length > 0) return { name, ok: false, detail: `a name split by concat! or a line continuation joins to: ${joined.join(", ")}` };
    return { name, ok: true, detail: "no non-comment line mentions one" };
  });
}

export function readNodeConfig(repo = REPO) {
  return Object.fromEntries(nodeConfigFiles(repo).map((p) => [p, readFileSync(join(repo, p), "utf8")]));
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
