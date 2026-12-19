/**
 * Tests for `node-independence.mjs` (R12-COVERAGE-7149). Registered by
 * `harness.test.mjs`, which the scripts job runs.
 *
 * A stand-in node serves the two series the check reads. `needsBrain` is the
 * failure this check exists to catch: a node whose passes stop (and which
 * halts) because no cognitive-lane process answers it. Each test names the
 * mutation of `node-independence.mjs` that should make it fail.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { brainReferences, joinedReferences, check, modeFor, judgeRunning, judgeStatic, nodeConfigFiles, nodeSourceFiles, readNodeConfig, readPeerLinkSource, peerLinkSourceFiles, judgeRules, qipLiterals, unlistedQipLiterals, macroBuiltQipNames, escapedLiterals, envNameListProblems } from "./node-independence.mjs";

// The one list rule (b) reads; qip-acceptance's independent_lane_deploy.rs reads the same file.
const NAMES = JSON.parse(readFileSync(new URL("./node-env-names.json", import.meta.url), "utf8")).names;

async function standInNode({ passes, halted = 0, expose = true }) {
  let n = 0;
  const server = createServer((req, res) => {
    if (req.url !== "/metrics" || !expose) { res.writeHead(404).end(); return; }
    n += 1;
    res.writeHead(200).end(`qip_edge_work_passes_total ${passes(n)}\nqip_edge_halted{source="kill_switch"} 0\nqip_edge_halted{source="policy"} ${halted}\n`);
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { url: `http://127.0.0.1:${server.address().port}`, close: () => new Promise((r) => server.close(r)) };
}
const instant = () => Promise.resolve();

test("a node whose passes rise with no cognitive lane holds", async () => {
  const node = await standInNode({ passes: (n) => n * 10 });
  try {
    const checks = await judgeRunning(node.url, { waitMs: 1, sleep: instant });
    assert.equal(checks.length, 3, "premise: all three running checks ran");
    assert.ok(checks.every((c) => c.ok), JSON.stringify(checks));
  } finally { await node.close(); }
});

// Mutation: `after > before` -> `after >= before` makes this pass.
test("a node whose passes stall because it waits on a brain fails", async () => {
  const node = await standInNode({ passes: () => 7 });
  try {
    const checks = await judgeRunning(node.url, { waitMs: 1, sleep: instant });
    const passes = checks.find((c) => /keeps running passes/.test(c.name));
    assert.equal(passes.ok, false);
    assert.match(passes.detail, /7 -> 7/);
  } finally { await node.close(); }
});

// Mutation: `halted === 0` -> `true`.
test("a node halted for a missing brain fails even while its passes rise", async () => {
  const node = await standInNode({ passes: (n) => n, halted: 1 });
  try {
    const checks = await judgeRunning(node.url, { waitMs: 1, sleep: instant });
    assert.equal(checks.find((c) => /not halted/.test(c.name)).ok, false);
    assert.equal(checks.find((c) => /keeps running passes/.test(c.name)).ok, true, "adjacent check is unaffected");
  } finally { await node.close(); }
});

// Mutation: return ok when the series is absent (treat null as zero or as pass).
test("an unreachable node and a node that does not expose the series each fail, never pass", async () => {
  const down = await judgeRunning("http://127.0.0.1:1", { waitMs: 1, sleep: instant });
  assert.equal(down.every((c) => !c.ok), true, JSON.stringify(down));
  const silent = await standInNode({ passes: (n) => n, expose: false });
  try {
    assert.equal((await judgeRunning(silent.url, { waitMs: 1, sleep: instant })).some((c) => c.ok), false);
  } finally { await silent.close(); }
  const missing = createServer((_, res) => res.writeHead(200).end("other_series 1\n"));
  await new Promise((r) => missing.listen(0, "127.0.0.1", r));
  try {
    const checks = await judgeRunning(`http://127.0.0.1:${missing.address().port}`, { waitMs: 1, sleep: instant });
    assert.equal(checks.filter((c) => !c.ok).length, 2, JSON.stringify(checks));
    assert.ok(checks.filter((c) => !c.ok).every((c) => /not exposed/.test(c.detail)), "the refusal says the series is missing");
  } finally { await new Promise((r) => missing.close(r)); }
});

test("a node address that is not loopback is refused before any request", async () => {
  const checks = await judgeRunning("http://203.0.113.9:8080", { waitMs: 1, sleep: instant });
  assert.equal(checks[0].ok, false);
  assert.match(checks[0].detail, /not a loopback/);
});

// Mutation: drop the comment filter, or the BRAIN pattern, in brainReferences.
test("the committed node configuration names no brain, and one that does is caught while a comment is not", () => {
  const real = judgeStatic(readNodeConfig());
  assert.ok(real.length > 30, `premise: every node module, the manifest and the unit were read, got ${real.length}`);
  assert.ok(nodeSourceFiles().some((p) => p.endsWith("/src/mesh.rs")), "premise: mesh.rs is among the files read");
  assert.ok(nodeSourceFiles().some((p) => p.includes("/src/event_fabric/")), "premise: the subdirectory is walked");
  assert.ok(nodeConfigFiles().some((p) => p.endsWith("qip-edge-node/Cargo.toml")), "premise: the manifest is read");
  assert.ok(nodeConfigFiles().some((p) => p.endsWith("templates/startup.sh.tftpl")), "premise: the unit is read");
  assert.ok(real.every((c) => c.ok), JSON.stringify(real));
  assert.equal(brainReferences("let url = env(\"QIP_DEEPBRAIN_URL\");").length, 1);
  assert.equal(brainReferences("QIP_FASTBRAIN_ENDPOINT=http://x").length, 1);
  // A `#` comment exists only in the unit and Cargo.toml (hash mode); in Rust a
  // leading `#` is an attribute and the line is read (reader round 88).
  assert.equal(brainReferences("# the node never calls qip-deepbrain", "hash").length, 0);
  assert.equal(brainReferences("// qip-fastbrain is not a dependency").length, 0);
  const bad = judgeStatic({ "node.rs": "fn f() {}\nlet u = \"http://qip-deepbrain:8080\";" });
  assert.equal(bad[0].ok, false);
  assert.match(bad[0].detail, /line 2/);
});

test("the full check holds only when static and running both hold", async () => {
  const good = await standInNode({ passes: (n) => n });
  try {
    const record = await check({ node: good.url, waitMs: 1, sleep: instant });
    assert.equal(record.held, true, JSON.stringify(record.checks));
    assert.equal(record.checks.length, Object.keys(readNodeConfig()).length + 4 + 3, "every scanned file, the four rule checks and the three running checks");
  } finally { await good.close(); }
  const stalled = await standInNode({ passes: () => 1 });
  try {
    assert.equal((await check({ node: stalled.url, waitMs: 1, sleep: instant })).held, false);
  } finally { await stalled.close(); }
});

// Mutation: put NODE_CONFIG back to main.rs, pass.rs and the unit only; the first three cases below must then pass judgeStatic.
test("a brain read anywhere in the node, a one-line env read, a Cargo dependency and an alias all fail judgeStatic", () => {
  const cases = {
    "backend/crates/apps/qip-edge-node/src/mesh.rs": "fn peer() {\n    let u = format!(\"http://{}\", \"qip-deepbrain:8080\");\n}",
    "backend/crates/apps/qip-edge-node/src/halt.rs": "let v = env::var(\"QIP_DEEP_BRAIN_URL\");",
    "backend/crates/apps/qip-edge-node/Cargo.toml": "[dependencies]\nqip-fastbrain = { path = \"../qip-fastbrain\" }",
    "backend/crates/apps/qip-edge-node/src/feed.rs": "let v = std::env::var(\"QIP_COGNITION_URL\");",
  };
  for (const [path, text] of Object.entries(cases)) {
    const [verdict] = judgeStatic({ [path]: text });
    assert.equal(verdict.ok, false, `${path} must fail: ${text}`);
  }
  // The real tree reads one mesh-style module and the manifest, and both pass.
  const real = readNodeConfig();
  assert.ok(Object.keys(real).some((p) => p.endsWith("/src/mesh.rs")));
  assert.ok(judgeStatic(real).every((c) => c.ok));
});

test("a scan that reads only main.rs, pass.rs and the unit would miss the mesh.rs case", () => {
  const three = Object.fromEntries(Object.entries(readNodeConfig()).filter(([p]) => /main\.rs$|pass\.rs$|startup\.sh\.tftpl$/.test(p)));
  assert.equal(Object.keys(three).length, 3);
  assert.ok(Object.keys(readNodeConfig()).length > Object.keys(three).length);
});

// The Rust suite reads the same token list (node-independence-tokens.json); these two
// are the spellings it once missed. Mutation: drop "brain" from alias_whole_tokens.
test("the shared token list refuses QIP_BRAIN_URL and a brain host, and not brainstorm or a comment", () => {
  assert.equal(brainReferences('let v = std::env::var("QIP_BRAIN_URL");').length, 1);
  assert.equal(brainReferences('let b = "brain-host:8080";').length, 1);
  assert.equal(brainReferences("let brainstorm = 1;").length, 0);
  assert.equal(brainReferences("// QIP_BRAIN_URL is not read").length, 0);
});

// Mutation: put brainReferences back to the line-start comment filter.
test("code after a block comment and a leading dereference are seen; a block comment holding the token is not", () => {
  assert.equal(brainReferences('/* x */ let u = "QIP_BRAIN_URL";').length, 1);
  assert.equal(brainReferences('*slot = "http://qip-deepbrain:8080";').length, 1);
  assert.equal(brainReferences('/* the node never reads\n * QIP_BRAIN_URL or qip-deepbrain\n */\nlet x = 1;').length, 0);
  assert.equal(brainReferences("let x = 1; // qip-deepbrain").length, 0);
  assert.equal(brainReferences("/* a /* nested */ qip-deepbrain */ let x = 1;").length, 0);
  assert.equal(brainReferences('let u = "http://qip-deepbrain:8080"; // c').length, 1);
  assert.equal(brainReferences("FOO=http://qip-deepbrain:8080").length, 1);
  assert.equal(brainReferences('let q = \'"\'; let u = "qip-deepbrain";').length, 1);
  assert.equal(brainReferences("fn f<'a>(x: &'a str) { let u = \"qip-deepbrain\"; }").length, 1);
});

// Mutation: read every file with the Rust lexer again (modeFor returns "rust" for all).
test("a shell glob in the unit does not hide a later brain line", () => {
  const unit = "chmod 0444 /etc/qip/*\nQIP_BRAIN_URL=x\n";
  const path = "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl";
  assert.equal(modeFor(path), "hash");
  assert.equal(modeFor("backend/crates/apps/qip-edge-node/Cargo.toml"), "hash");
  assert.equal(modeFor("backend/crates/apps/qip-edge-node/src/mesh.rs"), "rust");
  assert.equal(brainReferences(unit, modeFor(path)).length, 1);
  const bad = judgeStatic({ [path]: unit });
  assert.equal(bad[0].ok, false);
  assert.equal(brainReferences(unit, "rust").length, 0, "the Rust lexer is the mistake: it opens a block comment");
});

// Reader round 88. Mutation: drop every line starting with "#" in Rust mode.
test("an attribute-led code line is scanned", () => {
  assert.equal(brainReferences('#[allow(dead_code)] const X: &str = "QIP_BRAIN_URL";', "rust").length, 1);
  assert.equal(brainReferences('#[rustfmt::skip] const U: &str = "qip-deepbrain:8080";', "rust").length, 1);
  assert.equal(brainReferences("# QIP_BRAIN_URL=x", "hash").length, 0);
});

// Mutation: reset the string state at each line end.
test("a multi-line string literal is not cut at a slash-slash on its continuation line", () => {
  assert.equal(brainReferences('let s = "first line\n// QIP_BRAIN_URL\n";\nlet x = 1;').length, 1);
  assert.equal(brainReferences('let s = r#"first " line\n// QIP_BRAIN_URL\n"#;\nlet x = 1;').length, 1);
  assert.equal(brainReferences('let s = "a\nb";\n// QIP_BRAIN_URL').length, 0);
});

// Reader r92. Mutation: make joinedReferences return [] (disable the joined view).
test("the scan sees a brain name split by concat or a line continuation", () => {
  // Shapes the per-line scan reads as two harmless halves. The first three of each
  // family split where the per-line ALIAS pattern still catches `BRAIN_URL`, so the
  // premise is asserted on the shapes that dodge both per-line patterns.
  const hidden = [
    'const X: &str = concat!("QIP_DEEPBR", "AIN_URL");',
    'const X: &str = concat!("QIP_FASTBR", "AIN_URL");',
    'const X: &str = "QIP_DEEPBR\\\n    AIN_URL";',
    'const X: &str = "QIP_FASTBR\\\n    AIN_URL";',
  ];
  const asked = [
    'const X: &str = concat!("QIP_DEEP", "BRAIN_URL");',
    'const X: &str = concat!("QIP_FAST", "BRAIN_URL");',
    'const X: &str = "QIP_DEEP\\\n    BRAIN_URL";',
    'const X: &str = "QIP_FAST\\\n    BRAIN_URL";',
  ];
  for (const shape of hidden) {
    assert.equal(brainReferences(shape, "rust").length, 0, `premise: the per-line scan alone sees nothing in ${shape}`);
    assert.ok(joinedReferences(shape).length >= 1, `the joined view sees ${shape}`);
    assert.equal(judgeStatic({ "mesh.rs": shape })[0].ok, false);
  }
  for (const shape of asked) {
    assert.ok(joinedReferences(shape).length >= 1, `the joined view sees ${shape}`);
    assert.equal(judgeStatic({ "mesh.rs": shape })[0].ok, false);
  }
  assert.equal(joinedReferences('let a = concat!("qip", "_edge");\n// qip-deepbrain is not used').length, 0);
  assert.equal(judgeStatic({ "mesh.rs": 'let a = concat!("qip", "_edge");' })[0].ok, true);
});

// ---- Decisions 33.435 / 33.436: four named refusals, each with its own test, premise first. ----

const NODE_SRC_PREMISE = () => {
  const files = readNodeConfig();
  assert.ok(Object.keys(files).filter((p) => p.endsWith(".rs")).length > 30, "premise: every node module was read");
  assert.ok(Object.keys(files).some((p) => p.endsWith("/src/mesh.rs")), "premise: mesh.rs is read");
  return files;
};

// Rule (b). Mutation: make unlistedQipLiterals return [].
test("rule (b): every QIP_ literal in node and peer-link src is on the committed list, and an unlisted one is refused", () => {
  assert.ok(NAMES.length > 0, "premise: the list was read and is not empty");
  const peer = readPeerLinkSource();
  assert.ok(peerLinkSourceFiles().some((p) => p.endsWith("/src/wire.rs")), "premise: peer-link wire.rs is read");
  assert.ok(Object.keys(peer).length > 0, "premise: peer-link src was read");
  const files = NODE_SRC_PREMISE();
  const written = Object.entries({ ...files, ...peer }).filter(([p]) => p.endsWith(".rs")).flatMap(([, t]) => qipLiterals(t));
  assert.ok(written.length > 40, `premise: the scan saw the node's names, got ${written.length}`);
  const rule = judgeRules(files, peer).find((c) => /every QIP_ string literal/.test(c.name));
  assert.equal(rule.ok, true, rule.detail);
  assert.equal(unlistedQipLiterals('let n = "QIP_DEEPBRAIN_URL";', NAMES).length, 1);
  assert.equal(unlistedQipLiterals('let n = "qip_deepbrain_url";', NAMES).length, 1, "any letter case");
  assert.equal(unlistedQipLiterals('let n = "QIP_DEEPBR".to_owned() + "AIN_URL";', NAMES).length, 1);
  assert.equal(unlistedQipLiterals('let n = "QIP_VENUE_FEED";', NAMES).length, 0);
  assert.equal(unlistedQipLiterals('let m = "QIP_VENUE_FEED is not set";', NAMES).length, 0);
  assert.equal(unlistedQipLiterals('let n = "venue_feed"; // "QIP_DEEPBRAIN_URL"', NAMES).length, 0);
  const bad = judgeRules({ "node/src/mesh.rs": 'let n = "QIP_DEEPBRAIN_URL";' }, {}, NAMES).find((c) => /every QIP_ string literal/.test(c.name));
  assert.equal(bad.ok, false);
  assert.match(bad.detail, /mesh\.rs:1 QIP_DEEPBRAIN_URL/);
  const inPeer = judgeRules({}, { "peer/src/wire.rs": 'const N: &str = "QIP_PEER_X";' }, NAMES).find((c) => /every QIP_ string literal/.test(c.name));
  assert.equal(inPeer.ok, false, "a peer-link literal is read too");
});

// Mutation: make envNameListProblems return [].
test("rule (b): the committed list is non-empty, has no dead entry and names no brain", () => {
  const sources = { ...readNodeConfig(), ...readPeerLinkSource() };
  assert.ok(Object.keys(sources).length > 40, "premise: the sources were read");
  assert.deepEqual(envNameListProblems(NAMES, sources), []);
  assert.equal(envNameListProblems([...NAMES, "QIP_NOT_WRITTEN_ANYWHERE"], sources).length, 1);
  assert.ok(envNameListProblems([...NAMES, "QIP_DEEPBRAIN_URL"], sources).some((p) => /carries a brain token/.test(p)));
  assert.equal(envNameListProblems([], sources).length, 1);
  assert.equal(judgeRules(readNodeConfig(), readPeerLinkSource(), [])[0].ok, false, "an empty list fails the premise check");
});

// Rule (c). Mutation: make macroBuiltQipNames return [].
test("rule (c): format!, concat! and stringify! with a QIP_ literal are refused", () => {
  const files = NODE_SRC_PREMISE();
  for (const [p, t] of Object.entries(files).filter(([f]) => f.endsWith(".rs"))) assert.deepEqual(macroBuiltQipNames(t), [], p);
  for (const shape of [
    'let n = format!("QIP_{}", "DEEPBRAIN_URL");',
    'const N: &str = concat!("QIP_DEEP", "BRAIN_URL");',
    'let n = format!("{}", "qip_x");',
    'let n = stringify!("Qip_x");',
    'let n = format!(\n    "QIP_{}",\n    other(\')\'),\n);',
    'let n = std::format! [ "QIP_{}", a ];',
  ]) assert.equal(macroBuiltQipNames(shape).length, 1, shape);
  for (const shape of [
    'let n = format!("{}:{}", a, b);',
    'let n = "QIP_VENUE_FEED";',
    'let n = format!("{}", a) + "QIP_VENUE_FEED";',
    'let n = "format!(\\"QIP_x\\")";',
    'let n = reformat!("QIP_x");',
    '// format!("QIP_x")',
  ]) assert.deepEqual(macroBuiltQipNames(shape), [], shape);
  const bad = judgeRules({ "node/src/mesh.rs": 'let n = format!("QIP_{}", "X");' }, {}, NAMES).find((c) => /^rule \(c\)/.test(c.name));
  assert.equal(bad.ok, false);
  assert.match(bad.detail, /mesh\.rs:1 format! with QIP_\{\}/);
});

// Rule (d). Mutation: make escapedLiterals return [].
test("rule (d): a hex or unicode escape in a string literal is refused", () => {
  const files = NODE_SRC_PREMISE();
  for (const [p, t] of Object.entries(files).filter(([f]) => f.endsWith(".rs"))) assert.deepEqual(escapedLiterals(t), [], p);
  for (const shape of [
    'let n = "\\x44EEPBRAIN";',
    'let n = "\\u{44}EEPBRAIN";',
    'let n = b"\\x44EEP";',
    'let n = "a\\\\\\x44";',
  ]) assert.equal(escapedLiterals(shape).length, 1, shape);
  for (const shape of [
    'let n = "a\\nb\\t\\"c\\"";',
    'let n = "a\\\\xb";',
    'let n = r"\\x44";',
    "let n = '\\u{44}';",
    'let n = "x"; // "\\x44"',
  ]) assert.deepEqual(escapedLiterals(shape), [], shape);
  const bad = judgeRules({ "node/src/mesh.rs": 'let n = "\\x44EEPBRAIN";' }, {}, NAMES).find((c) => /^rule \(d\)/.test(c.name));
  assert.equal(bad.ok, false);
  assert.match(bad.detail, /mesh\.rs:1/);
});

// Every shape the readers named is refused by at least one rule; the isolating rows show a rule
// holding alone. Mutation: make any one rule a no-op and the row that names it fails.
test("each evading shape is refused by the rule that owns it", () => {
  assert.ok(NAMES.length > 0, "premise: the list was read");
  const refusing = (text) => {
    const file = { "node/src/mesh.rs": text };
    const out = [];
    if (!judgeStatic(file)[0].ok) out.push("a");
    const [, b, c, d] = judgeRules(file, {}, NAMES);
    if (!b.ok) out.push("b");
    if (!c.ok) out.push("c");
    if (!d.ok) out.push("d");
    return out;
  };
  const rows = [
    ['let n = format!("QIP_{}", "DEEPBRAIN_URL");', ["a", "b", "c"]],
    ['let n = "QIP_DEEP".to_owned() + "BRAIN_URL";', ["a", "b"]],
    ['let n = "\\x44EEPBRAIN";', ["d"]],
    ['let n = "QIP_DEEPBRAIN_URL";', ["a", "b"]],
    ['const N: &str = concat!("QIP_DEEP", "BRAIN_URL");', ["a", "b", "c"]],
    ['let n = "QIP_DEEPBR".to_owned() + "AIN_URL";', ["b"]],
    ['let n = format!("QIP_VENUE_FEED");', ["c"]],
    ['let n = "QIP_VENUE_FEED";', []],
  ];
  for (const [shape, want] of rows) assert.deepEqual(refusing(shape), want, shape);
});

// Mutation: append an evading form to qip-edge-node/src/mesh.rs. The deployed-node check then
// fails naming mesh.rs. Here the real tree must pass every rule.
test("the deployed node passes rules (b), (c) and (d) in every file", () => {
  const files = NODE_SRC_PREMISE();
  assert.ok(Object.keys(readPeerLinkSource()).length > 0, "premise: peer-link src was read");
  const checks = judgeRules(files, readPeerLinkSource());
  assert.equal(checks.length, 4, "premise: four rule checks ran");
  assert.ok(checks.every((c) => c.ok), JSON.stringify(checks.filter((c) => !c.ok)));
});
