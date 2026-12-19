/**
 * Tests for the GitOps plane-loss post-deploy check and record validator.
 * Imported by `harness.test.mjs`, which ci.yml's scripts job already runs, so
 * `node --test scripts/game-day/harness.test.mjs` runs them.
 *
 * Each test names the mutation of `gitops-plane-loss.mjs`, or of the thing it
 * reads, that should make it fail.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { RECORD_SCHEMA, declaredIn, declaredProbes, declaredProbesIn, declaredServices, isReady, judgeDeployed, planeReferences, planeWord, validateRecord } from "./gitops-plane-loss.mjs";

const REPOSITORY = join(fileURLToPath(new URL(".", import.meta.url)), "..", "..");

/** A deployed Knative-shaped service as `gcloud run services describe` prints one. */
const deployed = (over = {}) => ({
  metadata: {
    name: "qip-dev-api",
    labels: { "qip-workload": "api" },
    annotations: {
      "serving.knative.dev/creator": "qip-dev-kcc@algorik-qip-dev.iam.gserviceaccount.com",
      "serving.knative.dev/lastModifier": "qip-dev-kcc@algorik-qip-dev.iam.gserviceaccount.com",
      "run.googleapis.com/ingress": "internal",
    },
  },
  spec: { template: { spec: { containers: [{ image: "us-east4-docker.pkg.dev/p/r/qip-api@sha256:00", env: [{ name: "QIP_AUTONOMY", value: "paper" }] }] } } },
  status: { url: "https://qip-dev-api-x.a.run.app", conditions: [{ type: "Ready", status: "True" }] },
  ...over,
});

test("the word rule agrees with the Rust suite's, on the one shared list", () => {
  // Mutation: remove the `gitops` stem from `planeWord`, or from the Rust `plane_word`.
  const words = JSON.parse(readFileSync(new URL("./fixtures/plane-words.json", import.meta.url), "utf8"));
  assert.ok(words.plane.length > 5 && words.not_plane.length > 5, "premise: both lists are non-empty");
  for (const text of words.plane) assert.ok(planeWord(text), `${text} was not seen`);
  for (const text of words.not_plane) assert.equal(planeWord(text), null, `${text} was refused`);
});

test("a clean deployed service passes, and the reconciler's audit fields are the one exemption", () => {
  const document = deployed();
  assert.ok(isReady(document), "premise: the control is Ready");
  assert.ok(Object.values(document.metadata.annotations).some((v) => /kcc/.test(v)), "premise: the audit fields do name the reconciler");
  assert.deepEqual(judgeDeployed(["qip-dev-api"], { "qip-dev-api": document }), []);
});

test("a deployed service that names the plane anywhere it runs with is refused", () => {
  // Mutation: widen AUDIT_KEYS to every annotation, or stop walking `env`.
  const leaks = {
    env: (d) => d.spec.template.spec.containers[0].env.push({ name: "ARGOCD_SERVER", value: "x" }),
    "env value": (d) => d.spec.template.spec.containers[0].env.push({ name: "ENDPOINT", value: "gitops-gateway" }),
    label: (d) => (d.metadata.labels["app.kubernetes.io/managed-by"] = "argocd"),
    annotation: (d) => (d.metadata.annotations["argocd.argoproj.io/tracking-id"] = "x"),
    "a second container's command": (d) => d.spec.template.spec.containers.push({ command: ["sh", "-c", "# kargo\nrun"] }),
    "the cluster api": (d) => (d.spec.template.spec.containers[0].image = "container.googleapis.com/x"),
    "a non-audit annotation naming the reconciler": (d) => (d.metadata.annotations["note"] = "owned by qip-dev-kcc"),
  };
  for (const [what, mutate] of Object.entries(leaks)) {
    const document = deployed();
    mutate(document);
    assert.ok(planeReferences(document).length > 0, `${what} was not seen`);
    assert.ok(judgeDeployed(["qip-dev-api"], { "qip-dev-api": document }).length > 0, `${what} was not refused`);
  }
});

test("a missing, not-Ready or undeclared environment is a failure, not a pass", () => {
  // Mutation: treat a null document as passing, or an empty declaration as vacuously independent.
  assert.ok(judgeDeployed(["qip-dev-api"], {}).some((f) => /not deployed/.test(f)));
  const down = deployed({ status: { conditions: [{ type: "Ready", status: "False" }] } });
  assert.ok(judgeDeployed(["qip-dev-api"], { "qip-dev-api": down }).some((f) => /not Ready/.test(f)));
  assert.ok(judgeDeployed([], {}).some((f) => /nothing to prove/.test(f)));
  assert.ok(isReady({ terminalCondition: { state: "CONDITION_SUCCEEDED" } }), "the v2 shape is read too");
  assert.ok(!isReady({}));
});

test("the declared services are the repository's RunServices, every environment", () => {
  // Mutation: read only `.yaml` documents' first doc, or skip an environment.
  let total = 0;
  for (const environment of ["dev", "test", "stage", "prod"]) {
    const names = declaredServices(environment);
    assert.ok(names.length >= 3, `${environment} declares ${names.length}`);
    assert.ok(names.every((n) => n.startsWith(`qip-${environment}-`)), `${environment}: ${names}`);
    const directory = join(REPOSITORY, "infrastructure", "gitops", "envs", environment);
    const kinds = readdirSync(directory)
      .filter((f) => f.endsWith(".yaml"))
      .map((f) => (readFileSync(join(directory, f), "utf8").match(/^kind: RunService$/gm) ?? []).length)
      .reduce((a, b) => a + b, 0);
    assert.equal(names.length, kinds, `${environment}: names found vs RunService documents`);
    total += names.length;
  }
  assert.equal(total, 14);
});

test("a RunService is found in any document of a file", () => {
  // Mutation: read only the first document of a file.
  const text = "kind: ConfigMap\nmetadata:\n  name: cm\n---\napiVersion: x\nkind: \"RunService\"\nmetadata:\n  annotations:\n    a: b\n  name: qip-dev-late\n";
  assert.deepEqual(declaredIn(text), ["qip-dev-late"]);
  assert.deepEqual(declaredIn("kind: Job\nmetadata:\n  name: j\n"), []);
});

const when = (offsetSeconds) => new Date(Date.UTC(2026, 11, 7, 10, 0, 0) + offsetSeconds * 1000).toISOString();
const record = () => {
  const services = ["qip-dev-api", "qip-dev-fastbrain"];
  const rows = (offsets) => offsets.flatMap((o) => services.map((service) => ({ service, status: 200, at: when(o) })));
  return {
    schema: RECORD_SCHEMA,
    environment: "dev",
    services,
    fault: { controllers_scaled_to_zero: true, hold_seconds: 600 },
    probes: { before: rows([0]), during: rows([60, 180, 300, 420, 540, 600]), after: rows([700]) },
    reconciliation: { queued_change: { kind: "label", key: "qip-drill", value: "d-1" }, pending_commit_during_hold: true, applied_during_hold: false, applied_after_restore: true },
    revision_changed_during_hold: false,
    recreate: { cluster_destroyed: true, cluster_recreated_from_git: true, application_synced_healthy: true, services_restarted: 0, services_continuously_answering: true },
    verdict: "met",
  };
};

test("a drill record that held is accepted, and every way of overstating one is refused", () => {
  // Mutation: delete any one `need(...)` in validateRecord; each case below names its own.
  assert.deepEqual(validateRecord(record()), [], "premise: the control record is valid");
  const cases = {
    "a non-200 during the hold": (r) => (r.probes.during[3].status = 503),
    "a missing service in a phase": (r) => (r.probes.after = r.probes.after.filter((p) => p.service !== "qip-dev-fastbrain")),
    "a hold under 600 seconds": (r) => (r.fault.hold_seconds = 300),
    "too few probes of one service": (r) => (r.probes.during = r.probes.during.filter((p, i) => !(p.service === "qip-dev-api" && i > 4))),
    "probes that do not span the hold": (r) => r.probes.during.forEach((p, i) => (p.at = when(i))),
    "controllers not scaled": (r) => (r.fault.controllers_scaled_to_zero = false),
    "a digest-only queued change": (r) => (r.reconciliation.queued_change = { kind: "digest", key: "images", value: "sha256:0" }),
    "no queued change": (r) => delete r.reconciliation.queued_change,
    "a label with no value": (r) => (r.reconciliation.queued_change.value = ""),
    "no pending commit": (r) => (r.reconciliation.pending_commit_during_hold = false),
    "applied during the hold": (r) => (r.reconciliation.applied_during_hold = true),
    "never caught up": (r) => (r.reconciliation.applied_after_restore = false),
    "revision moved": (r) => (r.revision_changed_during_hold = true),
    "a restarted service on recreate": (r) => (r.recreate.services_restarted = 1),
    "recreate not synced": (r) => (r.recreate.application_synced_healthy = false),
    "prod": (r) => (r.environment = "prod"),
    "wrong schema": (r) => (r.schema = "x"),
  };
  for (const [what, mutate] of Object.entries(cases)) {
    const r = record();
    mutate(r);
    assert.ok(validateRecord(r).length > 0, `${what} was accepted as met`);
  }
  // A truthful miss is a valid record; a miss that the data does not explain is not.
  const miss = record();
  miss.probes.during[0].status = 503;
  miss.verdict = "missed";
  assert.deepEqual(validateRecord(miss), []);
  const understated = record();
  understated.verdict = "missed";
  assert.ok(validateRecord(understated).length > 0);
});

test("the recreate-from-Git procedure's every step exists in the repository", () => {
  // Mutation: rename the `suspend` or `apps` action in infra.yml, or delete an overlay.
  const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
  const infra = read(".github/workflows/infra.yml");
  for (const action of ["- up", "- apps", "- suspend"]) assert.ok(infra.includes(`          ${action}\n`), `infra.yml lacks the ${action} action`);
  assert.match(infra, /prod infrastructure is never changed from this workflow/, "premise: prod is refused");
  for (const environment of ["dev", "test", "stage"]) {
    assert.ok(readdirSync(join(REPOSITORY, "infrastructure/gitops/argocd/overlays", environment)).length > 0, `no Argo CD overlay for ${environment}`);
  }
  assert.ok(readdirSync(join(REPOSITORY, "infrastructure/gitops/bootstrap")).includes("argocd"), "the controllers' bootstrap manifests");
  const kustomizations = ["dev", "test", "stage", "prod"].map((e) => read(`infrastructure/gitops/envs/${e}/kustomization.yaml`));
  assert.ok(kustomizations.every((k) => /^images:/m.test(k)), "every environment's images record is in Git");
  const spec = read("docs/ops/game-days/gitops-plane-loss.md");
  assert.match(spec, /^## Scenario A: /m);
  assert.match(spec, /^## Scenario B: /m);
  for (const phrase of ["action: suspend", "action: apps", "deletion-policy", "probes.during", "gitops-plane-loss.mjs config", "gitops-plane-loss.mjs validate"]) {
    assert.ok(spec.includes(phrase), `the game-day spec lacks "${phrase}"`);
  }
});

test("Scenario A's step 2 refuses a re-stated digest and names a label visible on the service", () => {
  // Mutation: restore "an image digest already deployed, re-stated" as an allowed queued change.
  const spec = readFileSync(join(REPOSITORY, "docs/ops/game-days/gitops-plane-loss.md"), "utf8");
  const step2 = spec.slice(spec.indexOf("2. **Queue a change.**"), spec.indexOf("3. **Fault.**"));
  assert.ok(step2.length > 100, "premise: step 2 was found");
  assert.match(step2, /service-level\s+label/);
  assert.match(step2, /A re-stated image digest is refused/);
  assert.doesNotMatch(step2, /already deployed, re-stated, or a label/);
  assert.match(spec, /"queued_change": \{"kind": "label"/);
});

test("a Cloud Run v2 Service document shaped from the public schema is judged as the Knative one is", () => {
  // The fixture is written from the public run.googleapis.com/v2 Service
  // schema, NOT captured from a deployed service: a real describe document is
  // still unobserved, so this proves the judge's handling of the v2 shape and
  // nothing about what Cloud Run returns. Mutation: make isReady read only
  // status.conditions, or drop AUDIT_KEYS' creator/lastModifier exemption.
  const load = () => JSON.parse(readFileSync(new URL("./fixtures/cloud-run-v2-service.json", import.meta.url), "utf8"));
  const clean = load();
  assert.ok(isReady(clean), "premise: terminalCondition SUCCEEDED reads as Ready");
  assert.match(clean.creator, /kcc/, "premise: the audit fields name the reconciler and must be exempt");
  assert.equal(clean.labels["managed-by-cnrm"], "true", "premise: the marker label is present");
  assert.deepEqual(planeReferences(clean), []);
  assert.deepEqual(judgeDeployed(["qip-dev-api"], { "qip-dev-api": clean }), []);
  const env = load();
  env.template.containers[0].env.push({ name: "SYNC", value: "argocd" });
  assert.ok(judgeDeployed(["qip-dev-api"], { "qip-dev-api": env }).some((f) => /argo/.test(f)));
  const label = load();
  label.labels["app.kubernetes.io/managed-by"] = "kargo";
  assert.ok(planeReferences(label).length > 0);
  const failed = load();
  failed.terminalCondition.state = "CONDITION_FAILED";
  assert.ok(judgeDeployed(["qip-dev-api"], { "qip-dev-api": failed }).some((f) => /not Ready/.test(f)));
});

test("Config Connector's own management label does not fail a healthy deployed service, and nothing else cnrm passes", () => {
  // Mutation: delete RECONCILER_MARKER, or exempt the key whatever its value.
  const document = deployed();
  document.metadata.labels["managed-by-cnrm"] = "true";
  assert.ok(isReady(document), "premise: the control is Ready");
  assert.deepEqual(planeReferences(document), [], "the label alone was refused");
  assert.deepEqual(judgeDeployed(["qip-dev-api"], { "qip-dev-api": document }), []);
  for (const [what, mutate] of Object.entries({
    "another value under the key": (d) => (d.metadata.labels["managed-by-cnrm"] = "argocd"),
    "another cnrm label": (d) => (d.metadata.labels["cnrm-note"] = "x"),
    "a cnrm env value": (d) => d.spec.template.spec.containers[0].env.push({ name: "X", value: "managed-by-cnrm" }),
  })) {
    const leaking = deployed();
    leaking.metadata.labels["managed-by-cnrm"] = "true";
    mutate(leaking);
    assert.ok(planeReferences(leaking).length > 0, `${what} was not seen`);
  }
});

test("each service is probed on its own ingress container's health path, in its own region", () => {
  // Mutation: probe `/healthz` for all; take the first probe in the file (the sidecar's on api); default the region.
  const expected = { "qip-dev-api": "/api/v1", "qip-dev-fastbrain": "/health", "qip-dev-portal": "/sign-in", "qip-dev-openobserve": "/healthz" };
  const dev = Object.fromEntries(declaredProbes("dev").map((d) => [d.name, d]));
  assert.ok(Object.keys(dev).length >= 4, "premise: dev declares its services");
  for (const [name, path] of Object.entries(expected)) assert.equal(dev[name]?.path, path, name);
  assert.notEqual(dev["qip-dev-api"].path, "/healthz", "the api's /healthz is its envoy sidecar's");
  let total = 0;
  for (const environment of ["dev", "test", "stage", "prod"]) {
    for (const d of declaredProbes(environment)) {
      total += 1;
      assert.match(d.path, /^\/[A-Za-z0-9/_.-]*$/, `${d.name}: ${d.path}`);
      assert.match(d.location, /^[a-z]+-[a-z]+[0-9]$/, `${d.name}: ${d.location}`);
    }
  }
  assert.equal(total, 14);
  assert.throws(() => declaredProbesIn("kind: RunService\nmetadata:\n  name: qip-dev-x\nspec:\n  location: us-east4\n"), /no ingress container/);
  const sidecarFirst = "kind: RunService\nmetadata:\n  name: qip-dev-x\nspec:\n  location: us-east1\n  template:\n    containers:\n    - name: app\n      ports:\n      - containerPort: 8080\n      startupProbe:\n        httpGet:\n          path: /ready\n    - name: side\n      startupProbe:\n        httpGet:\n          path: /healthz\n";
  assert.deepEqual(declaredProbesIn(sidecarFirst), [{ name: "qip-dev-x", path: "/ready", location: "us-east1" }]);
  // A sidecar that precedes the ingress container and has no port, and a liveness path ahead of the startup path.
  const sidecarBefore = "kind: RunService\nmetadata:\n  name: qip-dev-y\nspec:\n  location: us-east4\n  template:\n    containers:\n    - name: side\n      startupProbe:\n        httpGet:\n          path: /decoy\n    - name: app\n      ports:\n      - containerPort: 8080\n      livenessProbe:\n        httpGet:\n          path: /live\n      startupProbe:\n        httpGet:\n          path: /ready\n";
  assert.deepEqual(declaredProbesIn(sidecarBefore), [{ name: "qip-dev-y", path: "/ready", location: "us-east4" }]);
});
