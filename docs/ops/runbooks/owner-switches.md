# The owner's switches

The settings below, each committed off, each turned on only by a person in a
reviewed diff followed by a plan that person reads. An agent may prepare
any of them and may not flip one: `scripts/agent-policy.json` makes every
environment's tfvars and the files declaring the switches protected paths —
an agent-authored change to them needs a person's approval of its head
commit, re-checked at deploy — and refuses an agent actor on `infra.yml`. Labels as in
[the operator runbook](../RUNBOOK.md).

## `execution_nodes_enabled` — dev's one execution node (W4.3)

**State: off.** `infrastructure/environments/dev/terraform.tfvars` declares
ADR 0035's node, `newyork-1` in `us-east4`, shadow mode, simulated venue
feed, with `boot_image = null` and `region_allocation = null`. With the flag
off the root hands the node module an empty map and the entry plans nothing
(`terraform/tests/execution-node-enable.tftest.hcl`, **ran**, 7 passed).

**Three prerequisites come first, and the plan checks them before anything
else** (`infrastructure/terraform/execution-nodes-enabled.tf`, the first
validation on `execution_nodes_enabled`). A node verifies the centre against a
committed trust bundle and speaks mutual TLS on a CA Service certificate, and
holds no shared key to fall back to (ADR 0110, ADR 0112), so with any of the
three null the flag is refused at plan rather than creating a machine whose
binary refuses to start and restarts for ever under `Restart=always`:

| Variable (root, `variables.tf` / `artefact-signing.tf`) | What it names | Where the value comes from | State |
|---|---|---|---|
| `google_tls_roots_file` | `infrastructure/trust/google-roots.pem`, the pinned GTS roots every process authenticates KMS and CA Service against | Committed 2026-10-31 (GTS Root R1, R3, R4; provenance in `infrastructure/trust/README.md`) | **Ready**; set it in dev's tfvars |
| `artefact_trust_bundle_file` | `infrastructure/trust/dev.json`, the public keys of the four KMS signing key versions | Rendered, never written: set `artefact_signing = { bundle_not_after = "<RFC 3339>" }` in dev's tfvars, `infra.yml action=plan`, read, `action=up` (creates the key ring and four HSM keys — **billed**); then `terraform output -json artefact_trust_bundle \| jq . > infrastructure/trust/dev.json` from the applied state, committed in the same diff that sets this variable | Needs the owner's billed apply |
| `certificate_authority` | A private CA Service pool and root (`security.tf`, `google_privateca_*`, all `count = local.cas_on`) | Set `certificate_authority = { location = "us-east4", organization = "<legal name>" }` in dev's tfvars (`max_certificate_lifetime_hours` defaults to 24, at most 24); plan, read, apply — **billed** (owner-decisions-2026-10-25 decision 5 defers it) | Needs the owner's billed apply |

The patch `docs/blueprint/lanes/l6-node-prereqs-protected.patch` carries the
dev tfvars lines for all three, the first live and the two billed ones
commented with the order above, because `environments/**` is a protected path.

To turn it on, in this order:

1. Uncomment `image_bake_subnet_cidr` in dev's tfvars, run `infra.yml`
   `action=plan`, read it, `action=up`.
2. Dispatch `image.yml` for `c4-highcpu-8`. Its run prints `self_link`:
   `projects/algorik-qip-dev/global/images/qip-execution-node-c4-highcpu-8-<commit12>-r<run>`.
3. In one reviewed diff: write that self-link into `boot_image`, write the
   allocation a person chose into `region_allocation` (ADR 0045 proposes one;
   proposing is not choosing), set `execution_nodes_enabled = true`.
4. `infra.yml` `action=plan`; read that it creates one node's subnet,
   identity, grants, template and group and nothing else; `action=up`.

The plan refuses step 3 with either value null, with nothing declared, with a
zero allocation, or with an image baked for a machine shape other than the
entry's `machine_type`.

## `cloud_build_private_pool_enabled` — builds in a private pool (R2.10, CICD-9097)

**State: off.** Builds run on GitHub-hosted runners. On, `module.build_pool`
creates a Cloud Build private pool `qip-dev-build` peered into the
Engineering VPC, the build identity `qip-build-dev` (reads the staged
source, writes its saved image under `out/` in the staging bucket, nothing
else), the bucket `<project>-qip-dev-build-source`, and four grants for the
pipeline's identity, whose one write is the checkout under `source/` — it
cannot write under `out/`, so the image id the pool reports and the image
the runner loads both come from the build identity, not from the identity
comparing them. `deploy.yml` reads the same tfvars line and submits
`infrastructure/cloudbuild/build-image.yaml`, which builds twice from
nothing cached and hands back an image only if both image ids agree; the
runner loads it, refuses a different id, and pushes, scans, signs and
attests as before.

To turn it on: set it `true` in dev's tfvars (dev only — the root refuses it
elsewhere), plan, read, apply; the next `deploy.yml` run builds in the pool.
A run before the apply fails naming the pool and builds nothing on the
runner instead.

What is open, said rather than hidden: the workers have public addresses
(`no_external_ip = false`) because the build fetches its base image from
Docker Hub and its crates from crates.io, and Cloud NAT does not translate a
peered producer network; `true` needs both served from inside the project
first: the base image from a Docker Hub remote repository, and crates from
crates.io's two hosts through an egress rule (Artifact Registry has no Cargo
remote). The module refuses `no_external_ip = true` unless the remote is named
and `restrict_egress` is on, and `modules/build-pool/tests` plans each refusal.
The root's `cloud_build_private_pool_private_egress` (release patch
`wave1204-B131-R12-CICD-10045-build-pool-private-egress-switch`) is the one
switch that creates the remote, writes the rules and sets the flag; nothing
sets it. **Not run**: no build has run in the pool, and the remote does not
exist.

## The SAST blocking threshold (R2.8, CICD-9105)

**State: on, at 7.0.** `scripts/sast-policy.json`'s `min_security_severity`
is the CodeQL security-severity at or above which a finding fails the `sast`
job, and so ci, and so `deploy.yml`'s gate. 7.0 is CodeQL's "high" band, the
band the Trivy gates stop on. There is no input or override; changing it is
an edit to that file, which is a protected path.

## Require `agent boundary` before merge — branch protection (GOV-9067, ADR 0117)

**State: not set by this repository, and it cannot be.** Branch protection
is a repository setting; no file in this tree creates it, and no agent may
change it. Until it is set, nothing stops an agent-authored pull request
that touches a protected path from being *merged* without a person's
approval — `deploy.yml`'s gate stops it from being *deployed*, judging every
commit since the last deployment, but a merged change already sits on `main`
for every later branch to build on.

What the check refuses, once required: a pull request whose commits carry an
agent marker and touch a protected path, unless a reviewer whose repository
permission is write, maintain or admin approved its **head commit**; a commit
declaring an `Agent-Role` outside that role's paths; and a protected change
with no agent marker unless every commit is signed by a person's registered
key or the head is approved the same way. It re-runs on every review, so an
approval turns it green without a push.

To turn it on — a person, in the GitHub settings, not an agent:

1. Settings → Rules → Rulesets → New branch ruleset (or Branches → branch
   protection rule) targeting `main`.
2. Require a pull request before merging, with at least one approval, and
   dismiss stale approvals when new commits are pushed.
3. Require status checks to pass, and add **`agent boundary`** (the job name
   in `.github/workflows/agent-boundary.yml`), alongside ci's checks.
4. Do not allow bypassing the above, including for administrators, and do not
   add any agent identity or GitHub App used by agent sessions to the bypass
   list.
5. Leave the merge queue off unless `agent-boundary.yml` gains a
   `merge_group` trigger: as written it judges pull requests, and a required
   check that never reports on a merge-group ref blocks every queued merge.

Signing your own commits (so your unmarked changes to protected paths need no
second approver): `git config commit.gpgsign true` with an SSH or GPG key
added to your GitHub account as a **signing** key. **Not verified here**:
whether the setting is on is visible only in the repository settings.

## Branch protection on `main` (R12 CICD-9066, CICD-9095)

**State: applied by hand, or not at all — this repository cannot see it.**
`recover/l016-cicd-037` declared it as a `github_branch_protection` resource
with the `integrations/github` provider. That was not ported: the provider
needs a GitHub token in whichever job plans it, and this repository's
workflows hold no such credential and may not take one from a repository
variable. So the settings are recorded here for the owner to apply in
*Settings → Branches* (or *Rules → Rulesets*) on `main`:

- **Require a pull request before merging**, with one approving review,
  **dismiss stale approvals on new commits**, and **require review from code
  owners** (`.github/CODEOWNERS` scales the reviewers by path risk).
- **Require status checks to pass**, branches up to date, naming ci's jobs
  as GitHub reports them: `format`, `clippy`, `test`, `attestation check`,
  `release build`, `dependency policy`, `security audit`, `cargo-deny`,
  `sbom`, `portal`, `landing`, `vulnerability scan`, `trunk meta-linter`,
  `infrastructure`, `secret scan`, `scripts`, `a changed rule is cited`,
  `change management hooks`, and every `sast / …` job. The recovered branch
  named `build / lint`, `build / clippy` and others that no workflow
  reports; a required check nobody reports blocks every merge for ever, so
  copy names from a recent run's checks list rather than from this page if
  the two disagree.
- **Do not allow bypassing** (include administrators), **no force pushes**,
  **no deletions**.

What holds without it, said so a reader does not overcount it:
`deploy.yml` refuses to sign a commit whose ci run was not a push to this
repository, or — dispatched — one with no successful push-started ci run
(`qip-acceptance`'s `deploy_provenance` suite runs that step), and the
workload identity provider admits only `refs/heads/` tokens from this
repository. Those keep an unreviewed pull request off a deployed
environment; only branch protection keeps one off `main`.

## v13.0 capability switches

Four v13.0 capabilities each have their own owner switch. Every switch is
**off** by default and is recorded in `qip-release-assurance`'s owner-switch
register. The release gate refuses a candidate that does not list each switch
as off with its cost ceiling and rollback path. An agent may prepare a switch
but may not flip one. Enabling any switch needs a recorded owner decision in
the dated owner-decisions record, naming the switch, the cost ceiling, the
period and the rollback path. Flipping a switch never relaxes the
paper-trading boundary: no switch opens a live order, moves real money or
calls an external service without a separate recorded decision and the
recorded amendment of the three paper-trading enforcement layers.

### `v13_crawler_fleet` — worldwide crawler fleet (R13-DATA-11013)

**State: off.** Off means no crawler fleet runs and no egress proxy serves
one. On, the fleet runs in the isolated scout zone with policy-controlled
egress through the proxy, a static egress identity and an audit record of
every fetch. It has no peering, VPN or route to the reflex fabric or the
service networks, and it obeys the stored legality decision before every
fetch. Enabling it needs a recorded owner decision.

**Cost ceiling:** USD 250 per month for crawl compute, egress proxy and
storage for manifests only, and zero while off. Crossing the ceiling stops the
fleet.

**Rollback:** set the switch off in a reviewed diff, redeploy and confirm the
fleet and its proxy are stopped; the crawl cursors and manifests stay as
durable records.

### `v13_model_providers` — frontier model providers (R13-MODEL-11032)

**State: off.** Off means the model gateway dispatches to no external
provider. On, the provider-neutral gateway routes admitted models per role
with spend caps, a usage ledger and failover. A model without an admitted
registry entry for the role is refused, and determinism-required work never
reaches the gateway. Enabling it needs a recorded owner decision.

**Cost ceiling:** USD 500 per month for model inference and evaluation calls
across all roles, plus the per-agent and per-strategy caps in the usage
ledger, and zero while off. An over-cap call is refused before dispatch.

**Rollback:** set the switch off in a reviewed diff and redeploy; the gateway
refuses external calls while the usage ledger and admitted registry entries
remain as records.

### `v13_qpu_jobs` — asynchronous QPU jobs (R13-QUANT-11027)

**State: off.** Off means no QPU job is submitted and only the simulated
provider and in-tree classical baselines run. On, QPU work is an asynchronous
job with submit, poll, timeout, cancel and capped retry; every job cost is
posted to the requesting strategy's subledger, and no result is used without
classical verification on the same problem. Enabling it needs a recorded owner decision.

**Cost ceiling:** USD 1,000 per month for QPU job time, queue and benchmark
runs, charged to requesting strategies, and zero while off. A job whose
expected value is below its cost is not submitted.

**Rollback:** set the switch off in a reviewed diff and redeploy; pending jobs
are cancelled and the classical baseline remains the path.

### `v13_profit_compounding` — profit compounding and reinvestment (R13-CAPITAL-11007)

**State: off.** Off means paper profit is not compounded or reinvested. On,
compounding happens only after the reserve floor, hedge capacity and stressed
liquidity are funded, and research or compute budget growth is proportional
to measured net paper profit. Enabling it needs a recorded owner decision.

**Cost ceiling:** USD 100 per month ceiling on research and compute budget
growth, capped by measured net paper profit (at most 10% of measured net
paper profit per period) and never external spend, and zero while off.
Reinvestment past a risk limit or leaving the reserve floor short is refused.

**Rollback:** set the switch off in a reviewed diff and redeploy; no booked
profit or ledger posting is edited, and the reserve floor check stays in
force.
