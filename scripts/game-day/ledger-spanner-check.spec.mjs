/**
 * The ledger-of-record post-deploy check's tests. Registered by
 * `harness.test.mjs`, which the scripts job runs, so CI runs these too.
 *
 * Each judgement is driven with the shape `gcloud`/`bq` answer in, first
 * admitting the healthy answer (the premise), then refusing the one thing
 * each check exists to catch. Each test names the mutation of
 * `ledger-spanner-check.mjs` that should make it fail.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { EXPECTED, check, commands, judgeCommitted, judgeFenced, judgeInstance, judgeIsolation, judgeRefused, names } from "./ledger-spanner-check.mjs";

const PROJECT = "algorik-qip-dev";
const N = names(PROJECT, "dev");

const healthyInstance = () => ({
  name: `projects/${PROJECT}/instances/${N.instance}`,
  config: `projects/${PROJECT}/instanceConfigs/nam3`,
  edition: "ENTERPRISE_PLUS",
  autoscalingConfig: { autoscalingLimits: { minProcessingUnits: 1000, maxProcessingUnits: 1000 } },
});
const healthyPolicy = () => ({ bindings: [{ role: "roles/spanner.databaseUser", members: [N.writer] }] });
const rows = (n) => ({ rows: [[String(n)]] });
const refusalEntry = () => [{ textPayload: "qip-ledgerd: refusing to start. the Spanner database cannot be reached" }];

/** The answers a healthy dev deployment gives, keyed by the command's identity. */
function fakeRun(overrides = {}) {
  const c = commands({ project: PROJECT, since: "2026-12-20T00:00:00Z" }, N);
  const answers = {
    instance: healthyInstance(),
    policy: healthyPolicy(),
    connections: [],
    committed: rows(3),
    fenced: rows(1),
    refused: refusalEntry(),
    ...overrides,
  };
  return (argv) => {
    const key = Object.keys(c).find((k) => JSON.stringify(c[k]) === JSON.stringify(argv));
    assert.ok(key, `an unexpected command was run: ${argv.join(" ")}`);
    const answer = answers[key];
    if (answer instanceof Error) throw answer;
    return answer;
  };
}

test("names follow modules/data and modules/ledgerd, and a ledger outside dev, stage and prod is refused", () => {
  assert.deepEqual(N, {
    instance: "qip-dev-global",
    database: "positions",
    writer: "serviceAccount:qip-dev-ledgerd@algorik-qip-dev.iam.gserviceaccount.com",
    registryWriter: "serviceAccount:qip-deepbrain-dev@algorik-qip-dev.iam.gserviceaccount.com",
    machine: "qip-dev-ledgerd",
  });
  assert.throws(() => names(PROJECT, "test"), /dev, stage or prod/);
  assert.throws(() => names("x$(reboot)", "dev"), /project/);
});

// Mutation: drop any one clause from judgeInstance.
test("the instance check admits Enterprise Plus on nam3 at 1000..1000 and refuses each departure", () => {
  assert.equal(judgeInstance(healthyInstance()).ok, true, "premise: the healthy answer is admitted");
  const edition = healthyInstance();
  edition.edition = "ENTERPRISE";
  assert.match(judgeInstance(edition).detail, /edition is ENTERPRISE,/);
  const regional = healthyInstance();
  regional.config = `projects/${PROJECT}/instanceConfigs/regional-us-east4`;
  assert.match(judgeInstance(regional).detail, /not the nam3 multi-region/);
  const scalesUp = healthyInstance();
  scalesUp.autoscalingConfig.autoscalingLimits.maxProcessingUnits = 3000;
  // Asserting the figure alone passed a mutation that judged only the floor:
  // the pass message prints the same "1000..3000". Assert the verdict too.
  assert.equal(judgeInstance(scalesUp).ok, false);
  assert.match(judgeInstance(scalesUp).detail, /1000\.\.3000; decision 33\.121/);
  const lowFloor = healthyInstance();
  lowFloor.autoscalingConfig.autoscalingLimits.minProcessingUnits = 100;
  assert.equal(judgeInstance(lowFloor).ok, false);
  assert.equal(judgeInstance(null).ok, false);
});

// Mutation: delete the `others` filter, or the BigQuery-connection filter.
test("the isolation check admits the writer alone and refuses any other member or a federated BigQuery connection", () => {
  const ctx = { ...N, project: PROJECT };
  assert.equal(judgeIsolation(healthyPolicy(), [], ctx).ok, true, "premise: the writer alone is admitted");
  const reader = healthyPolicy();
  reader.bindings.push({ role: "roles/spanner.databaseReader", members: ["serviceAccount:qip-dev-deepbrain@algorik-qip-dev.iam.gserviceaccount.com"] });
  assert.match(judgeIsolation(reader, [], ctx).detail, /also bound to serviceAccount:qip-dev-deepbrain@/);
  // The deep brain's registry account (R12-DATA-8014) is admitted in exactly
  // one role. Mutations: admit it in any role (the admin case passes and fails
  // its assertion); drop the `registryWriter` arm (the admitted case fails).
  assert.equal(N.registryWriter, "serviceAccount:qip-deepbrain-dev@algorik-qip-dev.iam.gserviceaccount.com");
  const registry = healthyPolicy();
  registry.bindings.push({ role: "roles/spanner.databaseUser", members: [N.registryWriter] });
  assert.equal(judgeIsolation(registry, [], ctx).ok, true, "premise: the registry account in databaseUser is admitted");
  const registryAdmin = healthyPolicy();
  registryAdmin.bindings.push({ role: "roles/spanner.databaseAdmin", members: [N.registryWriter] });
  assert.match(judgeIsolation(registryAdmin, [], ctx).detail, /also bound to serviceAccount:qip-deepbrain-dev@.*databaseAdmin/);
  const registryReader = healthyPolicy();
  registryReader.bindings.push({ role: "roles/spanner.databaseReader", members: [N.registryWriter] });
  assert.equal(judgeIsolation(registryReader, [], ctx).ok, false);
  const second = healthyPolicy();
  second.bindings.push({ role: "roles/spanner.databaseUser", members: [N.registryWriter, "serviceAccount:qip-fastbrain-dev@algorik-qip-dev.iam.gserviceaccount.com"] });
  assert.match(judgeIsolation(second, [], ctx).detail, /qip-fastbrain-dev@/);
  const shared = { bindings: [{ role: "roles/spanner.databaseUser", members: [N.writer, "group:analysts@example.com"] }] };
  assert.match(judgeIsolation(shared, [], ctx).detail, /group:analysts@example\.com/);
  const federated = [{ name: "projects/1/locations/us-east4/connections/ledger", cloudSpanner: { database: `projects/${PROJECT}/instances/qip-dev-global/databases/positions` } }];
  assert.match(judgeIsolation(healthyPolicy(), federated, ctx).detail, /BigQuery connection reads the ledger database/);
  assert.match(judgeIsolation({ bindings: [] }, [], ctx).detail, /holds no role/);
});

// Mutation: change `n > 0` to `n >= 0` in judgeCommitted or judgeFenced.
test("an empty ledger table, or one holding only its fence, is not a committed delivery", () => {
  assert.equal(judgeCommitted(rows(1)).ok, true, "premise: one posting is admitted");
  assert.equal(judgeCommitted(rows(0)).ok, false);
  assert.equal(judgeCommitted({ rows: [] }).ok, false);
  assert.equal(judgeFenced(rows(1)).ok, true, "premise: the fence row is admitted");
  assert.equal(judgeFenced(rows(0)).ok, false);
  const c = commands({ project: PROJECT, since: "2026-12-20T00:00:00Z" }, N);
  assert.ok(c.committed.at(-2).endsWith(`WHERE NOT STARTS_WITH(k, 'meta/')`), "the committed count must leave the fence out");
  assert.ok(c.fenced.at(-2).endsWith(`WHERE k = '${EXPECTED.fenceKey}'`));
});

// Mutation: change EXPECTED.refusal, or make judgeRefused accept any line.
test("the refused check wants the binary's own refusal sentence and nothing looser", () => {
  assert.equal(judgeRefused(refusalEntry()).ok, true, "premise: the refusal line is admitted");
  assert.equal(judgeRefused([{ textPayload: "qip-ledgerd started on 10.0.38.10:8443" }]).ok, false);
  assert.equal(judgeRefused([]).ok, false);
  assert.equal(judgeRefused([{ jsonPayload: { message: "qip-ledgerd: refusing to start. nope" } }]).ok, true);
});

// Mutation: make `check` set `held` from any one result, or swallow a read error as a pass.
test("the record holds only when all five checks hold, and an unreadable answer is a failure that says so", () => {
  const healthy = check({ project: PROJECT, environment: "dev", since: "2026-12-20T00:00:00Z" }, fakeRun());
  assert.deepEqual(healthy.checks.map((r) => r.check), ["instance", "isolation", "committed", "fenced", "refused"]);
  assert.equal(healthy.held, true, "premise: a healthy deployment holds");
  for (const key of ["instance", "policy", "connections", "committed", "fenced", "refused"]) {
    const broken = check({ project: PROJECT, environment: "dev", since: "2026-12-20T00:00:00Z" }, fakeRun({ [key]: new Error(`${key} denied`) }));
    assert.equal(broken.held, false, `${key} unreadable must not hold`);
    assert.ok(broken.checks.some((r) => !r.ok && r.detail.includes(`${key} denied`)), `${key}'s error must be named`);
  }
  assert.throws(() => check({ project: PROJECT, environment: "dev", since: "yesterday" }, fakeRun()), /--since/);
});
