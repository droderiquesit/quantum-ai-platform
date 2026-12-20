/**
 * The deployed-ledger lineage check's tests. Registered by `harness.test.mjs`.
 * Each test names the mutation of `ledger-lineage-check.mjs` that should fail it.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { check, fullWalk, judgeEvent, main, nodeReadCommand, readLedgerViaNode, readNodeMetrics, scaled, signalsRaised, DEFAULT_HEALTH_PORT, EXIT_NO_FILLS, NODE_BINARY, NODE_ENV_FILE, NODE_USER } from "./ledger-lineage-check.mjs";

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

// LEDGER-5014 (33.516). The default port was 9094 and the node serves its health
// surface on the module's `health_port`, 8080, so the documented invocation read
// nothing, reported UNMEASURED and exited 0: the exit-3 arm could never fire.
// Mutation: set DEFAULT_HEALTH_PORT back to 9094, or change the variable's default
// without the script's.
test("the script's default health port is the execution node module's health_port default", () => {
  const variables = readFileSync(new URL("../../infrastructure/terraform/modules/execution-node/variables.tf", import.meta.url), "utf8");
  const block = variables.slice(variables.indexOf('variable "health_port"'));
  const found = /default\s*=\s*(\d+)/.exec(block.slice(0, block.indexOf("\n}\n")));
  assert.ok(found, "premise: the variable declares a numeric default");
  assert.equal(DEFAULT_HEALTH_PORT, Number(found[1]));
  const template = readFileSync(new URL("../../infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl", import.meta.url), "utf8");
  assert.ok(template.includes("QIP_HEALTH_PORT=${health_port}"), "premise: the unit takes its port from the variable");
});

// Mutation: ignore args.port and hard-code another port, or drop the default.
test("without --health-port the ssh targets the default port, and with it that port", () => {
  const run = (extra) => {
    const calls = [];
    const spawn = (bin, args) => (calls.push([bin, ...args]), { status: 0, stdout: 'qip_edge_signals_raised_total{kind="a"} 2\n' });
    const code = main(["--events", "x", "--node", "n1", "--zone", "z", "--project", "p", ...extra], () => "[]", spawn);
    return { code, command: calls[0][calls[0].indexOf("--command") + 1] };
  };
  const quiet = (fn) => {
    const original = process.stdout.write.bind(process.stdout);
    process.stdout.write = () => true;
    try {
      return fn();
    } finally {
      process.stdout.write = original;
    }
  };
  const byDefault = quiet(() => run([]));
  assert.equal(byDefault.code, EXIT_NO_FILLS, "premise: a node with signals and no fills fails");
  assert.ok(byDefault.command.includes("http://127.0.0.1:8080/metrics"), byDefault.command);
  assert.ok(quiet(() => run(["--health-port", "9999"])).command.includes("127.0.0.1:9999/metrics"));
});

// Mutation: report `unmeasured` (exit 0) when a named node cannot be read, or drop node and
// port from the record.
test("a named node that cannot be read fails with its own record and says where it looked", () => {
  const read = () => "[]";
  const capture = (argv, spawn) => {
    const chunks = [];
    const original = process.stdout.write.bind(process.stdout);
    process.stdout.write = (c) => (chunks.push(String(c)), true);
    try {
      const code = main(argv, read, spawn);
      return { code, record: JSON.parse(chunks.join("")) };
    } finally {
      process.stdout.write = original;
    }
  };
  const argv = ["--events", "x", "--node", "n1", "--zone", "z", "--project", "p"];
  const failed = capture(argv, () => ({ status: 255, stdout: "", stderr: "ssh refused" }));
  assert.equal(failed.code, 1, "an unreachable node passed vacuously");
  assert.equal(failed.record.kind, "node-unreachable");
  assert.deepEqual(failed.record.node_input, { signals_raised: null, source: "IAP SSH /metrics", node: "n1", port: DEFAULT_HEALTH_PORT });
  assert.match(failed.record.problems[0], /n1.*8080/);
  const quiet = capture(argv, () => ({ status: 0, stdout: 'qip_edge_signals_raised_total{kind="a"} 0\n' }));
  assert.equal(quiet.code, 0, "a node that was read and raised nothing is UNMEASURED, not failed");
  assert.equal(quiet.record.kind, "unmeasured");
  assert.equal(quiet.record.node_input.port, DEFAULT_HEALTH_PORT);
  // Naming a node without where to find it is a usage error, not a quiet pass.
  assert.throws(() => main(["--events", "x", "--node", "n1"], read), /--node needs --zone and --project/);
  assert.throws(() => main([...argv, "--health-port", "nope"], read, () => ({ status: 0, stdout: "" })), /not a port/);
});

// ---- decisions 33.517 and 33.518: the ledger read made on the node -----------------------------------------

const NODE_ARGS = ["--node", "qip-dev-exec-newyork-1-ab12", "--zone", "us-east4-a", "--project", "proj-x", "--ledger", "https://10.0.38.10:8090", "--server-name", "qip-dev-ledgerd.proj-x.iam.gserviceaccount.com"];
const answer = (status, type, body) => `ledger-read: status ${status}\nledger-read: content-type ${type}\nledger-read: bytes ${Buffer.byteLength(body)}\n${body}`;
const capture = (fn) => {
  const chunks = [];
  const original = process.stdout.write.bind(process.stdout);
  process.stdout.write = (c) => (chunks.push(String(c)), true);
  let code;
  try {
    code = fn();
  } finally {
    process.stdout.write = original;
  }
  return { code, record: JSON.parse(chunks.join("")) };
};
/** A spawn that records every call and answers the ssh with `stdout`. */
const ssh = (stdout, extra = {}) => {
  const calls = [];
  const spawn = (bin, args, options) => {
    calls.push({ bin, args, options });
    return { status: 0, stdout, stderr: "", ...extra };
  };
  return { spawn, calls };
};

// Mutation: point the read at another route (`trial-balance`), drop the server
// name, or add a certificate flag, and the exact command below changes.
test("the fill events are read on the node over IAP SSH, as the node, with no certificate flag", () => {
  const { spawn, calls } = ssh(answer(200, "application/json; charset=utf-8", JSON.stringify([event()])));
  const { code, record } = capture(() => main(NODE_ARGS, undefined, spawn));
  assert.equal(code, 0);
  assert.equal(record.held, true);
  assert.equal(calls.length, 1);
  const [call] = calls;
  assert.equal(call.bin, "gcloud");
  assert.deepEqual(call.args.slice(0, 9), ["compute", "ssh", "qip-dev-exec-newyork-1-ab12", "--zone", "us-east4-a", "--project", "proj-x", "--tunnel-through-iap", "--quiet"]);
  const command = call.args[call.args.indexOf("--command") + 1];
  assert.equal(
    command,
    `sudo systemd-run --quiet --pipe --wait --uid=${NODE_USER} -p EnvironmentFile=${NODE_ENV_FILE} ${NODE_BINARY} ledger-read --ledger https://10.0.38.10:8090 --server-name qip-dev-ledgerd.proj-x.iam.gserviceaccount.com --read fill-events`,
  );
  for (const forbidden of ["curl", "--cert", "--key", "client.pem", ".key", "/etc/qip/execution-node/tls"]) {
    assert.ok(!command.includes(forbidden), `the command carries ${forbidden}: no certificate or key is a file the operator or curl reads`);
  }
});

// Mutation: drop the timeout from the spawn options and the call has none.
test("the ssh read has an explicit timeout", () => {
  const { spawn, calls } = ssh(answer(200, "application/json", "[]"));
  capture(() => main(NODE_ARGS, undefined, spawn));
  assert.ok(Number.isInteger(calls[0].options.timeout) && calls[0].options.timeout > 0 && calls[0].options.timeout <= 120000, JSON.stringify(calls[0].options));
});

// The unit the command runs as, its environment file and its binary are the
// ones the execution node's startup template writes; the certificate the
// binary presents is the CA-issued one the template's node.env asks for, with
// its trust roots at the path the template writes. Mutation: change a path in
// the template (the conf dir, the user, the binary, the roots file) or a
// constant here, and this fails.
test("the node's unit, environment file, binary and trust path are the template's", () => {
  const template = readFileSync(new URL("../../infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl", import.meta.url), "utf8");
  const confDir = template.match(/^readonly CONF_DIR=(\S+)$/m)?.[1];
  assert.ok(confDir, "the template names no CONF_DIR");
  assert.equal(NODE_ENV_FILE, `${confDir}/node.env`);
  assert.match(template, /cat >"\$CONF_DIR\/node\.env" <<EOF/);
  assert.match(template, new RegExp(`useradd --system --no-create-home --shell /usr/sbin/nologin ${NODE_USER}\\b`));
  assert.ok(template.includes(`[ -x ${NODE_BINARY} ]`), "the template does not check the binary this command runs");
  assert.match(template, /^QIP_TLS_MODE=cas$/m, "the node's certificate is the CA-issued one");
  assert.match(template, /^QIP_TLS_TRUST_ROOTS_PATH=\$CONF_DIR\/tls-trust-roots\.pem$/m);
  assert.match(template, /echo '\$\{cas_trust_roots_base64\}' \| base64 -d >"\$CONF_DIR\/tls-trust-roots\.pem"/);
  assert.match(template, /its key in memory only/, "the template no longer says the node's key is memory only; a certificate file would then exist and this decision is to be revisited");
  assert.ok(!/\.key\b|private[-_]key|tls-client/i.test(template.replace(/^#.*$/gm, "")), "the template writes a key or a client certificate file");
});

// Mutation: drop the `status !== 200` arm (a 503 with a `[]` body becomes "no fills").
test("a refused read is a failed check and never an empty array", () => {
  const cases = {
    "a 503": answer(503, "application/json", "[]"),
    "a 404": answer(404, "text/plain", "no ledger route"),
    "a 401": answer(401, "text/plain", ""),
    "an html page": answer(200, "text/html", "<html></html>"),
  };
  for (const [label, stdout] of Object.entries(cases)) {
    const { spawn } = ssh(stdout);
    const { code, record } = capture(() => main(NODE_ARGS, undefined, spawn));
    assert.equal(code, 1, label);
    assert.equal(record.kind, "fetch-failed", label);
    assert.notEqual(record.kind, "no-fills-booked", label);
    assert.equal(record.held, false, label);
  }
  // The honest empty answer is still the empty answer: a 200 with [] and no node input is UNMEASURED.
  const { spawn } = ssh(answer(200, "application/json", "[]"));
  const { record } = capture(() => main(NODE_ARGS, undefined, spawn));
  assert.equal(record.kind, "unmeasured");
});

// Mutation: treat a failed spawn, foreign output or a short body as an empty answer.
test("a node that cannot be asked, foreign output and a cut body each fail", () => {
  for (const [label, spawn] of Object.entries({
    "ssh exits nonzero": () => ({ status: 255, stdout: "", stderr: "" }),
    "ssh cannot start": () => ({ status: null, error: new Error("ENOENT"), stdout: "" }),
    "foreign output": () => ({ status: 0, stdout: "Welcome to Debian\n[]" }),
    "the answer is cut": () => ({ status: 0, stdout: "ledger-read: status 200\nledger-read: content-type application/json\nledger-read: bytes 400\n[]" }),
    "no output": () => ({ status: 0, stdout: "" }),
  })) {
    const { code, record } = capture(() => main(NODE_ARGS, undefined, spawn));
    assert.equal(code, 1, label);
    assert.equal(record.kind, "fetch-failed", label);
  }
  assert.equal(readLedgerViaNode({ node: "n", zone: "z", project: "p", ledger: "https://10.0.38.10:8090", serverName: "a.example", read: "fill-events" }, () => ({ status: 255 })).ok, false);
});

test("the command refuses what it was not built to ask", () => {
  const ok = { ledger: "https://10.0.38.10:8090", serverName: "a.example", read: "fill-events" };
  assert.ok(nodeReadCommand(ok).endsWith("--read fill-events"));
  assert.ok(nodeReadCommand({ ...ok, read: "postings", account: "inventory:paper-warehouse" }).endsWith("--read postings --account inventory:paper-warehouse"));
  for (const bad of [
    { ledger: "http://10.0.38.10:8090" },
    { ledger: "https://10.0.38.10:8090/x" },
    { ledger: "https://a b:8090" },
    { serverName: "A.example" },
    { serverName: "a;b.example" },
    { read: "custody-halts/ack" },
    { read: "postings" },
    { account: "inventory:x" },
    { read: "postings", account: "inventory:x;rm" },
  ]) {
    assert.throws(() => nodeReadCommand({ ...ok, ...bad }), undefined, JSON.stringify(bad));
  }
  assert.throws(() => main(["--ledger", "https://10.0.38.10:8090", "--node", "n"]), /needs --node, --zone, --project and --server-name/);
  assert.throws(() => main(["--events", "x", ...NODE_ARGS]), /two sources/);
});

// ---- decision 33.523 (5): adjacent behaviour of the node read --------------------------------------------

// The read must have exactly one source. A check given `--ledger` without the node
// coordinates must not fall back to a body in a file, to the node's metrics, or to
// anything it can find: it refuses before any process is spawned.
// Mutation: when `--node` is missing, fall through to `--events` or to an empty
// array (the `fetch-failed` arm becomes a "no fills" record and exit 3).
test("a ledger read without its node coordinates falls back to nothing and spawns nothing", () => {
  const spawned = [];
  const spawn = (...call) => (spawned.push(call), { status: 0, stdout: answer(200, "application/json", "[]") });
  for (const omit of ["--node", "--zone", "--project", "--server-name"]) {
    const argv = [...NODE_ARGS];
    argv.splice(argv.indexOf(omit), 2);
    assert.throws(() => main(argv, () => "[]", spawn), /needs --node, --zone, --project and --server-name/, omit);
  }
  assert.throws(() => main(["--ledger", "https://10.0.38.10:8090"], () => "[]", spawn), /needs --node/);
  assert.equal(spawned.length, 0, "a process was spawned for a read that could not be made");
  // And no way to ask for nothing at all.
  assert.throws(() => main([], () => "[]", spawn), /is required/);
});

// The route is the fill-events route and its body is the fills. A route that answered
// the ledger's operations (the desk's own movements and fundings) with a 200 and a
// JSON array is not fill events, whatever its status says, and must not read as held.
// Mutation: let `judgeEvent` skip the lineage keys when `source` is absent.
test("a route that answers operations instead of fill events is malformed, not held", () => {
  const operations = JSON.stringify([
    { operation_id: "desk:commerce-received:u1", origin: "desk", sequence: 1, kind: { physical_inventory: { to: { location: "paper-warehouse" } } } },
    { operation_id: "desk:funding:1", origin: "desk", sequence: 2, kind: { treasury: { amount: "100" } } },
  ]);
  const { spawn } = ssh(answer(200, "application/json", operations));
  const { code, record } = capture(() => main(NODE_ARGS, undefined, spawn));
  assert.equal(code, 1);
  assert.equal(record.kind, "malformed");
  assert.equal(record.held, false);
  assert.ok(record.problems.length >= 2, "each operation is a problem of its own");
  // The same route answering one event and one operation: the operation still spoils it.
  const mixed = JSON.stringify([event(), JSON.parse(operations)[0]]);
  const { record: partial } = capture(() => main(NODE_ARGS, undefined, ssh(answer(200, "application/json", mixed)).spawn));
  assert.equal(partial.held, false);
});

// One decoder reads the node's output, once. A body that itself looks like a ledger-read
// answer (a quoted copy of one inside an event, or a second set of header lines) is data,
// not a second set of facts: it must not change the status or the length the first
// header declared.
// Mutation: after the headers are read, decode the body again when it starts with
// `ledger-read:` (the nested 503 below then wins and the check fails).
test("the ledger-read output is decoded once and a body that imitates it is only a body", () => {
  const forged = answer(503, "text/plain", "refused");
  const body = JSON.stringify([event()]);
  const outer = answer(200, "application/json", body);
  const parsed = readLedgerViaNode({ node: "n", zone: "z", project: "p", ledger: "https://10.0.38.10:8090", serverName: "a.example", read: "fill-events" }, () => ({ status: 0, stdout: outer }));
  assert.deepEqual([parsed.ok, parsed.status, parsed.body], [true, 200, body]);
  // The whole of the answer is a body whose text is another answer: it is returned verbatim.
  const nested = answer(200, "text/plain", forged);
  const second = readLedgerViaNode({ node: "n", zone: "z", project: "p", ledger: "https://10.0.38.10:8090", serverName: "a.example", read: "fill-events" }, () => ({ status: 0, stdout: nested }));
  assert.equal(second.status, 200);
  assert.equal(second.body, forged, "a nested answer was decoded a second time");
  // And as events it is not an array of events: malformed, never a 503's refusal reaching the verdict as 'no fills'.
  const { record } = capture(() => main(NODE_ARGS, undefined, ssh(nested.replace("text/plain", "application/json")).spawn));
  assert.equal(record.kind, "malformed");
  // A header line smuggled before the real ones is foreign output, refused.
  const smuggled = `ledger-read: status 200\n${outer}`;
  assert.equal(readLedgerViaNode({ node: "n", zone: "z", project: "p", ledger: "https://10.0.38.10:8090", serverName: "a.example", read: "fill-events" }, () => ({ status: 0, stdout: smuggled })).ok, false);
});
