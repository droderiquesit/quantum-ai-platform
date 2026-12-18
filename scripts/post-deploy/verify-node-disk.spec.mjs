/**
 * Tests for `verify-node-disk.sh` (R12-FINOPS-8040). Registered by
 * `game-day/harness.test.mjs`, which the scripts job runs.
 *
 * A stand-in `gcloud` answers `disks list` and `disks describe` from a JSON
 * file, so each judgement is driven without a project. The healthy answer is
 * admitted first (the premise), then the one thing each check exists to
 * catch is refused. Each test names the mutation of the script that should
 * make it fail.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const SCRIPT = fileURLToPath(new URL("./verify-node-disk.sh", import.meta.url));
const POLICY = "https://www.googleapis.com/compute/v1/projects/p/regions/us-east4/resourcePolicies/qip-dev-journal-snapshots";

const disk = (over = {}) => ({
  name: "qip-dev-exec-newyork-1-abcd",
  zone: "us-east4-a",
  type: "https://www.googleapis.com/compute/v1/projects/p/zones/us-east4-a/diskTypes/hyperdisk-balanced",
  resourcePolicies: [POLICY],
  labels: { qip_journal: "true", component: "execution-node" },
  ...over,
});

function run(disks, { env = {} } = {}) {
  const dir = mkdtempSync(join(tmpdir(), "node-disk-"));
  try {
    writeFileSync(join(dir, "disks.json"), JSON.stringify(disks));
    writeFileSync(join(dir, "gcloud"), `#!/usr/bin/env bash
set -e
if [ "$3" = "list" ]; then
  # Honour the label terms of --filter the way gcloud does: a term the script does not send selects nothing.
  q='.[]'
  case "$*" in *labels.qip_journal=true*) q="$q | select(.labels.qip_journal == \\"true\\")";; esac
  case "$*" in *labels.component=execution-node*) q="$q | select(.labels.component == \\"execution-node\\")";; esac
  jq -r "$q | [.name, .zone] | @tsv" "${dir}/disks.json"; exit 0
fi
if [ "$3" = "describe" ]; then jq --arg n "$4" '.[] | select(.name == $n)' "${dir}/disks.json"; exit 0; fi
echo "unexpected: $*" >&2; exit 9
`);
    chmodSync(join(dir, "gcloud"), 0o755);
    const r = spawnSync("bash", [SCRIPT], { encoding: "utf8", env: { PATH: `${dir}:${process.env.PATH}`, PROJECT: "p", REGION: "us-east4", ENVIRONMENT: "dev", ...env } });
    return { code: r.status, out: r.stdout + r.stderr };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("a hyperdisk journal disk carrying the schedule passes", () => {
  const r = run([disk()]);
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /hyperdisk-balanced with the journal snapshot schedule attached/);
});

// Mutation: drop the `hyperdisk-balanced` comparison.
test("a pd-balanced disk fails even with the schedule attached", () => {
  const r = run([disk({ type: "https://www.googleapis.com/compute/v1/projects/p/zones/us-east4-a/diskTypes/pd-balanced" })]);
  assert.equal(r.code, 1);
  assert.match(r.out, /not hyperdisk-balanced/);
});

// Mutation: make the policy select always true, or drop the select.
test("a disk with no schedule, and a disk with only some other policy, each fail", () => {
  assert.match(run([disk({ resourcePolicies: undefined })]).out, /no journal snapshot schedule/);
  const other = run([disk({ resourcePolicies: [POLICY.replace("journal-snapshots", "placement")] })]);
  assert.equal(other.code, 1);
  assert.match(other.out, /no journal snapshot schedule/);
});

// Mutation: the schedule of another environment must not satisfy this one.
test("another environment's schedule does not satisfy this environment", () => {
  const r = run([disk({ resourcePolicies: [POLICY.replace("qip-dev-", "qip-stage-")] })]);
  assert.equal(r.code, 1);
});

// Mutation: delete the `-ge 1` check, so an empty list passes vacuously.
test("no journal disk at all fails: nothing deployed proves nothing", () => {
  const r = run([]);
  assert.equal(r.code, 1);
  assert.match(r.out, /nothing to prove/);
});

// Mutation: stop at the first disk instead of checking each.
test("every disk is checked, so a healthy first disk cannot hide a bad second one", () => {
  const r = run([disk(), disk({ name: "qip-dev-exec-newyork-1-efgh", resourcePolicies: [] })]);
  assert.equal(r.code, 1);
  assert.match(r.out, /efgh: no journal snapshot schedule/);
});

// Mutation: hard-code `qip-dev-` instead of the environment asked about.
test("the schedule is matched against the environment asked about, not a fixed one", () => {
  const stage = POLICY.replace("qip-dev-", "qip-stage-");
  assert.equal(run([disk({ resourcePolicies: [stage] })], { env: { ENVIRONMENT: "stage" } }).code, 0);
  assert.equal(run([disk({ resourcePolicies: [POLICY] })], { env: { ENVIRONMENT: "stage" } }).code, 1);
});

// Mutation: drop `AND labels.component=execution-node` from the script's --filter.
test("a pd-balanced ledger disk and a broker disk labelled qip_journal beside a good node disk exit 0", () => {
  const ledger = disk({ name: "qip-dev-ledgerd-archive", type: "https://www.googleapis.com/compute/v1/projects/p/zones/us-east4-a/diskTypes/pd-balanced", resourcePolicies: undefined, labels: { qip_journal: "true", component: "ledgerd" } });
  const broker = disk({ name: "qip-dev-fabric-journal-0", resourcePolicies: undefined, labels: { qip_journal: "true", component: "event-fabric-broker" } });
  const r = run([ledger, broker, disk()]);
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /qip-dev-exec-newyork-1-abcd/);
  assert.doesNotMatch(r.out, /ledgerd-archive|fabric-journal/);
});

test("with only a ledger and a broker disk the script finds no node disk and fails", () => {
  const ledger = disk({ name: "qip-dev-ledgerd-archive", labels: { qip_journal: "true", component: "ledgerd" } });
  const r = run([ledger]);
  assert.equal(r.code, 1);
  assert.match(r.out, /nothing to prove/);
});
