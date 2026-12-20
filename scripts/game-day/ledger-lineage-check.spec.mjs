/**
 * The deployed-ledger lineage check's tests. Registered by `harness.test.mjs`.
 * Each test names the mutation of `ledger-lineage-check.mjs` that should fail it.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { check, fullWalk, judgeEvent, main, readNodeMetrics, scaled, signalsRaised, EXIT_NO_FILLS } from "./ledger-lineage-check.mjs";

const digest = "a".repeat(64);
const event = (over = {}) => ({
  source: { cell: "london-1", session: 1, journal_sequence: 7, journal_digest: digest, order_id: "london-1-1", ...over.source },
  postings: over.postings ?? [
    { account: "trading:paper", direction: "debit", unit: "USD", amount: "1050.00" },
    { account: "position:XNYS:AAA", direction: "credit", unit: "USD", amount: "1050.00" },
  ],
  settlement_state: over.settlement_state,
});

test("a healthy export holds, and counts its events and orders", () => {
  const record = check([event(), event({ source: { order_id: "london-1-2", journal_sequence: 9 } })]);
  assert.equal(record.held, true);
  assert.equal(record.events, 2);
  assert.equal(record.orders, 2);
  assert.equal(record.walk, "ledger-only");
});

// Mutation: delete the empty-array branch in check() and a ledger that booked nothing passes.
test("an empty export fails rather than passing over zero events", () => {
  assert.equal(check([]).held, false);
});

// Mutation: return exit 1 for the no-fills record, or give a malformed event the no-fills kind.
test("a ledger that booked no fills, with a node that raised signals, has its own record and exit code", () => {
  const files = { "x": "[]", "m": 'qip_edge_signals_raised_total{kind="enter"} 4\n' };
  const read = (path) => files[path];
  assert.equal(check([]).kind, "no-fills-booked");
  assert.match(check([]).problems[0], /no producer on this configuration/);
  assert.equal(main(["--events", "x", "--node-metrics", "m"], read), EXIT_NO_FILLS);
  assert.equal(EXIT_NO_FILLS, 3);
  const malformed = [event({ source: { order_id: "" } })];
  assert.equal(check(malformed).kind, "malformed");
  assert.equal(main(["--events", "x"], () => JSON.stringify(malformed)), 1);
});

// Mutation: exit 3 whenever the export is empty (drop the signals test): the first three arms fail.
test("no fills with no signal, an unreadable /metrics, or no node named is UNMEASURED and exits 0", () => {
  const cases = [
    ["zero signals", { x: "[]", m: 'qip_edge_signals_raised_total{kind="enter"} 0\n' }, ["--events", "x", "--node-metrics", "m"]],
    ["series absent", { x: "[]", m: "qip_edge_work_passes_total 9\n" }, ["--events", "x", "--node-metrics", "m"]],
    ["unreadable file", { x: "[]" }, ["--events", "x", "--node-metrics", "missing"]],
    ["no node given", { x: "[]" }, ["--events", "x"]],
  ];
  for (const [label, files, argv] of cases) {
    const read = (path) => {
      if (!(path in files)) throw new Error("no such file");
      return files[path];
    };
    assert.equal(main(argv, read), 0, label);
  }
  const record = (() => {
    const chunks = [];
    const original = process.stdout.write.bind(process.stdout);
    process.stdout.write = (c) => (chunks.push(String(c)), true);
    try {
      main(["--events", "x"], () => "[]");
    } finally {
      process.stdout.write = original;
    }
    return JSON.parse(chunks.join(""));
  })();
  assert.equal(record.kind, "unmeasured");
  assert.equal(record.node_input.signals_raised, null);
});

// Mutation: sum only the first kind, or read a --node-env copy as the input.
test("signals are summed across every kind, and absent is not zero", () => {
  assert.equal(signalsRaised('qip_edge_signals_raised_total{kind="a"} 2\nqip_edge_signals_raised_total{kind="b"} 3\n'), 5);
  assert.equal(signalsRaised("# HELP qip_edge_signals_raised_total x\n"), null);
  assert.equal(signalsRaised(""), null);
  assert.equal(signalsRaised('qip_edge_signals_raised_total{kind="a"} 0\n'), 0);
});

// Mutation: treat a non-zero ssh exit as an empty exposition (return stdout anyway).
test("the node's /metrics is read over IAP SSH and a failed ssh is unreadable", () => {
  const calls = [];
  const ok = (bin, args) => (calls.push([bin, ...args]), { status: 0, stdout: 'qip_edge_signals_raised_total{kind="a"} 1\n' });
  const text = readNodeMetrics({ node: "n1", zone: "us-east4-a", project: "p" }, ok);
  assert.equal(signalsRaised(text), 1);
  assert.equal(calls[0][0], "gcloud");
  assert.ok(calls[0].includes("--tunnel-through-iap"), "the ssh does not go through IAP");
  assert.equal(readNodeMetrics({ node: "n1", zone: "z", project: "p" }, () => ({ status: 255, stdout: "partial" })), null);
  assert.equal(readNodeMetrics({ node: "n1", zone: "z", project: "p" }, () => ({ status: 0, stdout: "", error: new Error("spawn")} )), null);
});

// Mutation: make the route answer operations (events()) instead of fill events; the check must fail, and as malformed, not as no fills.
test("a route answering operations rather than fill events fails as malformed", () => {
  const operations = [{ kind: "operation", operation: "post", id: "op-1", at: "2026-12-19T00:00:00Z" }, { kind: "operation", operation: "post", id: "op-2", at: "2026-12-19T00:00:01Z" }];
  const record = check(operations);
  assert.equal(record.held, false);
  assert.equal(record.kind, "malformed");
  assert.equal(main(["--events", "x"], () => JSON.stringify(operations)), 1);
});

// Mutation: ignore the spawned walk's status in main(), and a failing full walk still exits 0.
test("with --journal the full walk runs through qip ledger-lineage and its exit code decides", () => {
  const events = JSON.stringify([event()]);
  const calls = [];
  const spawn = (bin, args) => { calls.push([bin, ...args]); return { status: calls.length === 1 ? 0 : 1, stdout: "", stderr: "" }; };
  assert.equal(main(["--events", "e.json", "--journal", "j.json", "--qip", "/bin/qip"], () => events, spawn), 0);
  assert.deepEqual(calls[0], ["/bin/qip", "ledger-lineage", "--journal", "j.json", "--events", "e.json"]);
  assert.equal(main(["--events", "e.json", "--journal", "j.json"], () => events, spawn), 1);
  assert.equal(fullWalk("qip", "j", "e", () => ({ status: null, stdout: "", stderr: "" })).status, 1);
});

test("without --journal the full walk is not run and the record says so", () => {
  const calls = [];
  assert.equal(main(["--events", "e.json"], () => JSON.stringify([event()]), (...a) => { calls.push(a); return { status: 0 }; }), 0);
  assert.equal(calls.length, 0);
  assert.equal(check([event()]).full_walk, "not run");
});

// Mutation: drop the order_id test in judgeEvent and the blank order id passes.
test("an event with no order id fails at the first hop", () => {
  const problems = judgeEvent(event({ source: { order_id: "" } }), 0);
  assert.ok(problems.some((p) => p.includes("order_id")), problems.join("; "));
});

// Mutation: skip the digest pattern and a truncated digest passes.
test("a journal digest that is not a sha-256 fails", () => {
  assert.ok(judgeEvent(event({ source: { journal_digest: "abc" } }), 0).some((p) => p.includes("journal_digest")));
});

// Mutation: skip the balance loop and an unbalanced event passes.
test("postings that do not balance in a unit fail", () => {
  const problems = judgeEvent(event({ postings: [
    { account: "trading:paper", direction: "debit", unit: "USD", amount: "10" },
    { account: "position:XNYS:AAA", direction: "credit", unit: "USD", amount: "9.99" },
  ] }), 0);
  assert.ok(problems.some((p) => p.includes("do not balance")), problems.join("; "));
});

test("an unknown settlement state fails and a known one passes", () => {
  assert.ok(judgeEvent(event({ settlement_state: "lost" }), 0).some((p) => p.includes("settlement_state")));
  assert.deepEqual(judgeEvent(event({ settlement_state: "in_settlement" }), 0), []);
});

test("decimals compare exactly, with no float", () => {
  assert.equal(scaled("0.1") + scaled("0.2"), scaled("0.3"));
  assert.equal(scaled("1e3"), null);
});

// Mutation: delete the Array.isArray branch in check() and an error object is walked as events.
test("a body that is not an array is malformed, not no fills", () => {
  const record = check({ error: "forbidden" });
  assert.equal(record.kind, "malformed");
  assert.equal(record.held, false);
});
