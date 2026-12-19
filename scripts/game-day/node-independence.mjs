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

/** The peer-link crate's `src/`: the node reads its variable names through constants declared
 * there (`wire.rs`), so rule (b) of 33.435/33.436 reads these files for literals too. */
export const PEER_LINK_SRC = "backend/crates/edge/qip-peer-link/src";

export function peerLinkSourceFiles(repo = REPO) {
  return nodeSourceFiles(repo, PEER_LINK_SRC);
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


// ---------------------------------------------------------------------------------------
// Decisions 33.435 / 33.436: four named refusals over whole shapes, not over every way Rust
// can build a string. A scan that decodes string building case by case only ever catches the
// case the last reader named (reader rounds r88, r92, r93). What these leave out is a node that
// assembles an endpoint at run time from pieces no literal reveals; the running half
// (`--node`, 33.192) observes that.
// ---------------------------------------------------------------------------------------

/** The committed list of `QIP_` names the node may read, beside the token file. */
const ENV_NAMES = JSON.parse(readFileSync(join(REPO, "scripts/game-day/node-env-names.json"), "utf8"));

/**
 * Every string literal of a Rust file, read from the comment-free code (so a literal inside a
 * comment is not one). `body` is the source text between the quotes, escapes unprocessed.
 * Mirrors `lex_literals` in independent_lane_deploy.rs. The spans of char literals come back
 * too: a balanced-delimiter walk must step over `'('`.
 */
function lexLiterals(text) {
  const lines = codeLines(text, "rust");
  const code = lines.map((l) => l.text).join("\n");
  const starts = [];
  let offset = 0;
  for (const l of lines) { starts.push(offset); offset += l.text.length + 1; }
  const lineAt = (pos) => {
    let at = 0;
    for (let k = 0; k < starts.length && starts[k] <= pos; k += 1) at = k;
    return lines[at]?.line ?? 1;
  };
  const isWord = (ch) => ch !== undefined && /[A-Za-z0-9_]/.test(ch);
  const literals = [];
  const chars = [];
  let i = 0;
  while (i < code.length) {
    const ch = code[i];
    const wordStart = !isWord(code[i - 1]) || (code[i - 1] === "b" && !isWord(code[i - 2]));
    if (ch === "r" && wordStart) {
      let j = i + 1;
      while (code[j] === "#") j += 1;
      if (code[j] === '"') {
        const close = `"${"#".repeat(j - i - 1)}`;
        const found = code.indexOf(close, j + 1);
        const stop = found < 0 ? code.length : found;
        const after = found < 0 ? code.length : found + close.length;
        literals.push({ line: lineAt(i), body: code.slice(j + 1, stop), raw: true, start: i, end: after });
        i = after;
        continue;
      }
    }
    if (ch === '"') {
      let j = i + 1;
      while (j < code.length && code[j] !== '"') j += code[j] === "\\" ? 2 : 1;
      literals.push({ line: lineAt(i), body: code.slice(i + 1, j), raw: false, start: i, end: j + 1 });
      i = j + 1;
      continue;
    }
    if (ch === "'") {
      if (code[i + 1] === "\\") {
        let end = -1;
        for (let k = i + 3; k < Math.min(i + 8, code.length); k += 1) if (code[k] === "'") { end = k; break; }
        if (end >= 0) { chars.push({ start: i, end: end + 1 }); i = end + 1; continue; }
      } else if (code[i + 1] !== undefined && code[i + 2] === "'") {
        chars.push({ start: i, end: i + 3 });
        i += 3;
        continue;
      }
    }
    i += 1;
  }
  return { code, literals, chars };
}

export const stringLiterals = (text) => lexLiterals(text).literals;

const QIP_START = /^qip_/i;

/** The name a literal that starts `QIP_` carries: its leading identifier, so `QIP_DROP_COPY_ENDPOINT for the fill channel` is `QIP_DROP_COPY_ENDPOINT`. */
export const qipName = (body) => body.match(/^[A-Za-z0-9_]*/)[0];

/** Every literal in `text` that starts `QIP_` in any letter case, as `{ line, name }`. */
export function qipLiterals(text) {
  return stringLiterals(text).filter((l) => QIP_START.test(l.body)).map((l) => ({ line: l.line, name: qipName(l.body) }));
}

/** Rule (b): `QIP_` literals whose name is not on the committed list. */
export function unlistedQipLiterals(text, names = ENV_NAMES.names) {
  const listed = new Set(names);
  return qipLiterals(text).filter((l) => !listed.has(l.name));
}

/**
 * Rule (c): `format!`, `concat!` or `stringify!` with a string-literal argument that starts `QIP_`
 * in any letter case, anywhere inside the macro's delimiters. A name assembled from pieces
 * (`format!("QIP_{}", "DEEPBRAIN_URL")`) is not whole in any literal, so this refuses the
 * assembly itself rather than decoding what it builds.
 */
export function macroBuiltQipNames(text) {
  const { code, literals, chars } = lexLiterals(text);
  const skip = [...literals, ...chars].sort((a, b) => a.start - b.start);
  const hits = [];
  const opener = /(?<![A-Za-z0-9_])(format|concat|stringify)\s*!\s*([(\[{])/g;
  for (let m = opener.exec(code); m !== null; m = opener.exec(code)) {
    if (skip.some((r) => r.start <= m.index && m.index < r.end)) continue; // named inside a string or char literal
    const open = m.index + m[0].length - 1;
    let depth = 0;
    let end = code.length;
    let s = skip.findIndex((r) => r.start >= open);
    if (s < 0) s = skip.length;
    for (let pos = open; pos < code.length; ) {
      if (s < skip.length && skip[s].start === pos) { pos = skip[s].end; s += 1; continue; }
      const c = code[pos];
      if (c === "(" || c === "[" || c === "{") depth += 1;
      else if (c === ")" || c === "]" || c === "}") { depth -= 1; if (depth === 0) { end = pos; break; } }
      pos += 1;
    }
    for (const l of literals) {
      if (l.start > open && l.end <= end && QIP_START.test(l.body)) hits.push({ line: l.line, macro: m[1], body: l.body });
    }
  }
  return hits;
}

/** Rule (d): a `\x` or `\u` escape inside a (non-raw) string literal. `\\x` is an escaped backslash, not an escape. */
export function escapedLiterals(text) {
  return stringLiterals(text).filter((l) => {
    if (l.raw) return false;
    for (let k = 0; k < l.body.length; k += 1) {
      if (l.body[k] !== "\\") continue;
      if (l.body[k + 1] === "x" || l.body[k + 1] === "u") return true;
      k += 1;
    }
    return false;
  }).map((l) => ({ line: l.line, body: l.body }));
}

/**
 * Rule (b)'s premises: the list is non-empty, has no dead entry (each name appears as such a
 * literal in the node or peer-link source) and no entry carries a brain token. Each is a problem
 * string; none means the list is sound.
 */
export function envNameListProblems(names, sources) {
  if (!Array.isArray(names) || names.length === 0) return ["the list of names the node may read is empty"];
  const problems = [];
  const written = new Set(Object.values(sources).flatMap((text) => qipLiterals(text).map((l) => l.name)));
  for (const name of names) {
    if (!written.has(name)) problems.push(`dead entry ${name}: no string literal in node or peer-link src carries it`);
    if (BRAIN.test(name) || ALIAS.test(name)) problems.push(`${name} carries a brain token`);
  }
  return problems;
}

const where = (hits, show) => hits.slice(0, 3).map((h) => `${h.file}:${h.line} ${show(h)}`).join("; ");

/**
 * The four rules over the node's `.rs` files and (for rule (b)) the peer-link crate's. Rule (a)
 * is `judgeStatic`. Each rule is one named check so a refusal says which shape it refused.
 */
export function judgeRules(nodeFiles, peerFiles = {}, names = ENV_NAMES.names) {
  const rust = Object.entries(nodeFiles).filter(([p]) => modeFor(p) === "rust");
  const all = [...rust, ...Object.entries(peerFiles).filter(([p]) => modeFor(p) === "rust")];
  const collect = (entries, rule) => entries.flatMap(([file, text]) => rule(text).map((h) => ({ ...h, file })));
  const unlisted = collect(all, (t) => unlistedQipLiterals(t, names));
  const problems = envNameListProblems(names, Object.fromEntries(all));
  const built = collect(rust, macroBuiltQipNames);
  const escaped = collect(rust, escapedLiterals);
  return [
    {
      name: "rule (b) the committed list of names the node may read is non-empty, has no dead entry and names no brain",
      ok: problems.length === 0,
      detail: problems.length === 0 ? `${names.length} names, each written as a literal` : problems.slice(0, 3).join("; "),
    },
    {
      name: "rule (b) every QIP_ string literal in node and peer-link src is on the committed list",
      ok: unlisted.length === 0,
      detail: unlisted.length === 0 ? `${all.length} files read` : where(unlisted, (h) => h.name),
    },
    {
      name: "rule (c) no format!, concat! or stringify! takes a string literal that starts QIP_",
      ok: built.length === 0,
      detail: built.length === 0 ? "none" : where(built, (h) => `${h.macro}! with ${h.body}`),
    },
    {
      name: "rule (d) no string literal in node src holds a \\x or \\u escape",
      ok: escaped.length === 0,
      detail: escaped.length === 0 ? "none" : where(escaped, (h) => h.body),
    },
  ];
}

export function readNodeConfig(repo = REPO) {
  return Object.fromEntries(nodeConfigFiles(repo).map((p) => [p, readFileSync(join(repo, p), "utf8")]));
}

/** The peer-link crate's `.rs` files, by repo-relative path, for rule (b). */
export function readPeerLinkSource(repo = REPO) {
  return Object.fromEntries(peerLinkSourceFiles(repo).map((p) => [p, readFileSync(join(repo, p), "utf8")]));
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
  const config = readNodeConfig(repo);
  const checks = [
    ...judgeStatic(config),
    ...judgeRules(config, readPeerLinkSource(repo)),
    ...(await judgeRunning(node, { waitMs, fetchImpl, sleep })),
  ];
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
