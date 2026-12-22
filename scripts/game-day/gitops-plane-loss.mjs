/**
 * R12-RES-9176, "GitOps plane loss: workloads keep running; recreate from
 * Git". The post-deploy check and the drill's record validator.
 *
 *   node scripts/game-day/gitops-plane-loss.mjs config  --project P --env dev [--region R]
 *   node scripts/game-day/gitops-plane-loss.mjs probe   --project P --env dev --token-file F [--region R]
 *   node scripts/game-day/gitops-plane-loss.mjs validate docs/ops/game-days/gitops-plane-loss/<date>-<env>.json
 *
 * The region is each service's own `spec.location`, read from the committed
 * manifest; `--region` overrides it and nothing else supplies one.
 *
 * `config` is the post-deploy check. It reads the DEPLOYED Cloud Run
 * configuration (`gcloud run services describe`, read-only) of every
 * RunService the environment's manifests declare, and refuses any that names
 * the GitOps management plane in a value it runs with, or that does not
 * exist, or is not Ready. The repository's acceptance test
 * (`gitops_independence.rs`) reads the manifests; this reads what Cloud Run
 * actually holds, which is the thing that has to survive the plane's loss.
 *
 * `probe` is the external probe the drill takes before, during and after the
 * fault: one authenticated GET of each service's own health path, the
 * `startupProbe` path of its ingress container as the manifest declares it
 * (`/api/v1`, `/health`, `/sign-in`, `/healthz`; the services do not share one,
 * and the envoy sidecar's `/healthz` on port 9900 is not the service). The token is
 * read from a file (an operator's `gcloud auth print-identity-token`), never
 * from the environment or an argument. Ingress is internal-only for the
 * services (see the manifests), so the probe must run from a host in the
 * environment's VPC; a probe that cannot reach a service reports the
 * service unreachable, and the drill cannot pass on it.
 *
 * `validate` refuses a drill record whose `met` the record does not support.
 * The drill itself is `docs/ops/game-days/gitops-plane-loss.md`; nothing here
 * scales a controller or touches a cluster.
 *
 * Dev tooling. Node built-ins only. Not run by the builder of this file: it
 * needs a deployed environment.
 */
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

export const RECORD_SCHEMA = "qip.game-day.gitops-plane-loss/v1";
const HERE = dirname(fileURLToPath(import.meta.url));
const REPOSITORY = join(HERE, "..", "..");

/**
 * The same word rule as `gitops_independence.rs`'s `plane_word`, and held to
 * it by `fixtures/plane-words.json`, which both read. A word that STARTS with
 * a plane stem names the plane; so do the Google container and fleet APIs
 * and the phrase "control plane".
 */
export function planeWord(text) {
  const lowered = String(text).toLowerCase();
  for (const fragment of ["google_container_", "google_gke", "container.googleapis.com", "gkehub", "connectgateway", "control-plane", "control_plane", "controlplane"]) {
    if (lowered.includes(fragment)) return fragment;
  }
  const words = lowered.split(/[^a-z0-9]+/).filter(Boolean);
  for (let i = 0; i < words.length; i += 1) {
    for (const stem of ["argo", "kargo", "gitops", "kcc", "gke", "cnrm"]) {
      if (words[i].startsWith(stem)) return words[i];
    }
    if (words[i] === "control" && words[i + 1] === "plane") return "control plane";
  }
  return null;
}

/**
 * Output-only fields Cloud Run fills with the identity that last wrote the
 * service. When Config Connector created the revision these are the
 * reconciler's service account; they record who acted, not what the service
 * depends on, and they are the only fields exempted.
 */
const AUDIT_KEYS = new Set(["serving.knative.dev/creator", "serving.knative.dev/lastModifier", "creator", "lastModifier"]);

/**
 * Config Connector marks every resource it manages with the label
 * `managed-by-cnrm: "true"`. It records who manages the object and is no
 * dependency of the running service, so the exact pair is exempt; any other
 * value under that key, and any other `cnrm` word, is still refused. The
 * exemption is needed because `planeWord` reads `cnrm` as the plane, and a
 * healthy Config Connector-created service would otherwise always fail.
 */
const RECONCILER_MARKER = { "managed-by-cnrm": "true" };

/** Every place in a deployed service document that names the plane: `[path, word]`. */
export function planeReferences(document) {
  const found = [];
  const walk = (value, path) => {
    if (value === null || value === undefined) return;
    if (typeof value === "object") {
      for (const [key, child] of Object.entries(value)) {
        if (AUDIT_KEYS.has(key)) continue;
        if (RECONCILER_MARKER[key] !== undefined && child === RECONCILER_MARKER[key]) continue;
        const word = planeWord(key);
        if (word) found.push([`${path}.${key}`, word]);
        walk(child, `${path}.${key}`);
      }
      return;
    }
    const word = planeWord(value);
    if (word) found.push([path, word]);
  };
  walk(document, "$");
  return found;
}

/** Names of the RunService documents in one file's text, whichever document of the file they are. */
export function declaredIn(text) {
  const names = [];
  for (const document of text.split(/^---\s*$/m)) {
    const kind = /^kind:\s*["']?([A-Za-z]+)["']?/m.exec(document)?.[1];
    if (kind !== "RunService") continue;
    let inMetadata = false;
    for (const line of document.split("\n")) {
      if (/^metadata:\s*$/.test(line)) {
        inMetadata = true;
        continue;
      }
      if (!inMetadata) continue;
      if (/^[^ \t]/.test(line)) {
        inMetadata = false;
        continue;
      }
      const name = /^[ \t]+name:\s*["']?([a-z0-9-]+)["']?/.exec(line)?.[1];
      if (name) {
        names.push(name);
        break;
      }
    }
  }
  return names;
}

/**
 * `{name, path, location}` of each RunService in one file's text: the health
 * path is the `startupProbe` of the first container that publishes a port (the
 * service's ingress container, ahead of any sidecar), and the location is the
 * manifest's own `spec.location`. A service whose manifest gives neither is
 * thrown on, not defaulted: a probe of a guessed path reports a healthy
 * service as down, or a path that answers for the wrong container as up.
 */
export function declaredProbesIn(text) {
  const found = [];
  for (const document of text.split(/^---\s*$/m)) {
    if (/^kind:\s*["']?RunService["']?/m.exec(document) === null) continue;
    const name = declaredIn(document)[0];
    const afterPort = document.slice(Math.max(0, document.search(/containerPort:/)));
    const path = /startupProbe:[\s\S]*?\bpath:\s*["']?(\/[^\s"']*)["']?/.exec(afterPort)?.[1];
    const location = /^  location:\s*["']?([a-z0-9-]+)["']?/m.exec(document)?.[1];
    if (!name || !path || !location || !document.includes("containerPort:")) {
      throw new Error(`RunService ${name ?? "(unnamed)"}: no ingress container startupProbe path or no spec.location in the manifest`);
    }
    found.push({ name, path, location });
  }
  return found;
}

/** Names of the RunService documents under `infrastructure/gitops/envs/<env>/`. */
export function declaredServices(environment, root = REPOSITORY) {
  return declaredProbes(environment, root).map((d) => d.name);
}

/** `{name, path, location}` of every RunService under `infrastructure/gitops/envs/<env>/`. */
export function declaredProbes(environment, root = REPOSITORY) {
  const directory = join(root, "infrastructure", "gitops", "envs", environment);
  return readdirSync(directory)
    .filter((f) => /\.ya?ml$/.test(f))
    .sort()
    .flatMap((file) => declaredProbesIn(readFileSync(join(directory, file), "utf8")));
}

/** Is a deployed service Ready? Knative v1 `status.conditions` or v2 `terminalCondition`. */
export function isReady(document) {
  const conditions = document?.status?.conditions;
  if (Array.isArray(conditions)) return conditions.some((c) => c.type === "Ready" && c.status === "True");
  return document?.terminalCondition?.state === "CONDITION_SUCCEEDED";
}

/**
 * The post-deploy judgement over deployed documents (`{name: document|null}`):
 * every declared service exists, is Ready, and names nothing of the plane.
 * Returns the failures; empty means the deployed configuration is independent.
 */
export function judgeDeployed(declared, deployed) {
  const failures = [];
  if (declared.length === 0) failures.push("no RunService is declared for the environment; there is nothing to prove independent");
  for (const name of declared) {
    const document = deployed[name];
    if (!document) {
      failures.push(`${name}: not deployed`);
      continue;
    }
    if (!isReady(document)) failures.push(`${name}: not Ready`);
    for (const [path, word] of planeReferences(document)) failures.push(`${name}: ${path} names the management plane (${word})`);
  }
  return failures;
}

function gcloud(args) {
  return JSON.parse(execFileSync("gcloud", [...args, "--format=json"], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }));
}

function describeService(project, region, name) {
  try {
    return gcloud(["run", "services", "describe", name, "--project", project, "--region", region]);
  } catch {
    return null;
  }
}

function option(argv, name, fallback) {
  const at = argv.indexOf(`--${name}`);
  return at >= 0 ? argv[at + 1] : fallback;
}

/**
 * The drill record's judgement. A record is `met` only if the services kept
 * answering through the whole hold, the controllers were really at zero,
 * reconciliation really paused, and the plane came back and caught up.
 */
export function validateRecord(record) {
  const problems = [];
  const need = (condition, message) => {
    if (!condition) problems.push(message);
  };
  need(record?.schema === RECORD_SCHEMA, `schema is not ${RECORD_SCHEMA}`);
  const services = Array.isArray(record?.services) ? record.services : [];
  need(services.length > 0, "the record names no service");
  need(["dev", "test", "stage"].includes(record?.environment), "environment must be dev, test or stage; prod is never drilled from a record");
  need(record?.fault?.controllers_scaled_to_zero === true, "fault.controllers_scaled_to_zero is not true");
  need(Number.isFinite(record?.fault?.hold_seconds) && record.fault.hold_seconds >= 600, "fault.hold_seconds is under 600");
  const probes = (phase) => (Array.isArray(record?.probes?.[phase]) ? record.probes[phase] : []);
  for (const phase of ["before", "during", "after"]) {
    const rows = probes(phase);
    need(rows.length > 0, `probes.${phase} is empty`);
    for (const service of services) {
      const mine = rows.filter((row) => row.service === service);
      need(mine.length > 0, `probes.${phase} holds no probe of ${service}`);
      need(mine.every((row) => row.status === 200), `probes.${phase} holds a non-200 probe of ${service}`);
    }
  }
  const during = probes("during");
  for (const service of services) {
    need(during.filter((row) => row.service === service).length >= 5, `probes.during holds fewer than five probes of ${service}; a single probe is not a hold`);
  }
  const stamps = during.map((row) => Date.parse(row.at)).filter(Number.isFinite);
  need(stamps.length === during.length && Math.max(...stamps) - Math.min(...stamps) >= 540_000, "probes.during does not span the hold (540 s of the 600 s minimum)");
  // A re-stated digest leaves the service identical whether or not the
  // reconciler ran, so only a service-level label (a field Config Connector
  // would write, and revert) can show the pause.
  const queued = record?.reconciliation?.queued_change;
  need(queued?.kind === "label" && typeof queued.key === "string" && queued.key.length > 0 && typeof queued.value === "string" && queued.value.length > 0, "reconciliation.queued_change is not a service label {kind, key, value}: a re-stated digest cannot prove reconciliation paused");
  need(record?.reconciliation?.pending_commit_during_hold === true, "reconciliation.pending_commit_during_hold is not true: no commit waited unreconciled, so a pause was not shown");
  need(record?.reconciliation?.applied_during_hold === false, "reconciliation.applied_during_hold is not false");
  need(record?.reconciliation?.applied_after_restore === true, "reconciliation.applied_after_restore is not true");
  need(record?.revision_changed_during_hold === false, "revision_changed_during_hold is not false: the routed revision moved while the plane was down");
  const recreate = record?.recreate;
  if (recreate !== undefined && recreate !== null) {
    need(recreate.cluster_destroyed === true && recreate.cluster_recreated_from_git === true, "recreate does not record the cluster destroyed and recreated from Git");
    need(recreate.application_synced_healthy === true, "recreate.application_synced_healthy is not true");
    need(recreate.services_restarted === 0, "recreate.services_restarted is not 0");
    need(recreate.services_continuously_answering === true, "recreate.services_continuously_answering is not true");
  }
  // A `met` record must be supported by everything above; any other verdict
  // must have something above to stand on, or it understates a drill that held.
  if (record?.verdict === "met") return problems;
  return problems.length > 0 ? [] : [`verdict is ${JSON.stringify(record?.verdict)} but the record supports met`];
}

async function main(argv) {
  const [mode, ...rest] = argv;
  if (mode === "validate") {
    let bad = 0;
    for (const file of rest) {
      const problems = validateRecord(JSON.parse(readFileSync(file, "utf8")));
      if (problems.length > 0) {
        bad += 1;
        console.error(`${file}:\n  ${problems.join("\n  ")}`);
      } else {
        console.log(`${file}: ok`);
      }
    }
    return bad === 0 ? 0 : 1;
  }
  const project = option(rest, "project");
  const environment = option(rest, "env");
  const regionOverride = option(rest, "region");
  if (!project || !environment) {
    console.error("usage: gitops-plane-loss.mjs config|probe --project P --env dev [--region R] [--token-file F] | validate FILE...");
    return 2;
  }
  const probes = declaredProbes(environment);
  const declared = probes.map((d) => d.name);
  if (mode === "config") {
    const deployed = {};
    for (const { name, location } of probes) deployed[name] = describeService(project, regionOverride ?? location, name);
    const failures = judgeDeployed(declared, deployed);
    for (const failure of failures) console.error(`FAIL: ${failure}`);
    if (failures.length === 0) console.log(`ok: ${declared.length} deployed service(s) are Ready and name nothing of the GitOps plane`);
    return failures.length === 0 ? 0 : 1;
  }
  if (mode === "probe") {
    const tokenFile = option(rest, "token-file");
    if (!tokenFile) {
      console.error("--token-file is required: the token is never read from the environment or an argument");
      return 2;
    }
    const token = readFileSync(tokenFile, "utf8").trim();
    const rows = [];
    for (const { name, path, location } of probes) {
      const document = describeService(project, regionOverride ?? location, name);
      const url = document?.status?.url ?? document?.uri;
      let status = 0;
      if (url) {
        try {
          const response = await fetch(`${url}${path}`, { headers: { authorization: `Bearer ${token}` }, signal: AbortSignal.timeout(10_000) });
          status = response.status;
        } catch {
          status = 0;
        }
      }
      rows.push({ service: name, status, at: new Date().toISOString() });
    }
    console.log(JSON.stringify(rows));
    return rows.every((row) => row.status === 200) ? 0 : 1;
  }
  console.error(`unknown mode ${mode}`);
  return 2;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).then((code) => process.exit(code));
}
