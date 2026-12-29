# Development-agent controls

R12 GOV-9067, SEC-9068, SEC-9077, SEC-9078, SEC-9084, CICD-9076, CICD-9082,
CICD-9083 (W6.7); decision recorded in
[ADR 0117](../../adr/0117-the-development-agent-guard-and-the-sast-gate-are-node-scripts-on-workflow-paths-judged-by-a-committed-policy.md). What CI enforces about the agents that write this
repository, where each rule lives, and what none of it can see. Labels as in
[the operator runbook](../RUNBOOK.md).

## The pieces

| Piece | What it refuses |
|---|---|
| `scripts/agent-policy.json` | The rules: agent markers, the role table (the agents' own "Paths you may change"), protected paths, the unmarked protected-change rule, the workflows no agent may start, lane budget ceilings (minutes, USD, tokens), and the sandbox's egress allow-list and quotas |
| `scripts/agent-guard.mjs change` | An agent-authored change outside the role its `Agent-Role:` trailer declares; an unknown role; an agent-authored change touching a protected path without a person's approval **of the head commit**; a change with **no** agent marker touching a protected path unless every non-merge commit is signed by a person's registered key (not GitHub's web-flow key) or a person approved the head commit. The committer is read as well as the author |
| `scripts/agent-guard.mjs dispatch` | An agent actor starting `deploy.yml`, `infra.yml`, `fleet.yml`, `image.yml`, `vendor.yml` or `branch-cleanup.yml`. Each runs it as its first step, from the default branch, before it authenticates |
| `scripts/agent-guard.mjs sandbox` | A sandbox workflow that references a secret, can mint an OIDC token, names an environment, grants any write, runs on `pull_request_target`, has a job with no time limit, or leaves the lane's network open (no group firewall, no `no_new_privs`, lane not under the firewalled group, no egress proxy, no egress verdict) |
| `scripts/agent-lanes.mjs` | A lane plan with no acceptance command, no or an over-ceiling budget (minutes, USD, tokens), a cycle, a path the lane's role may not edit, or two lanes owning one boundary with no order between them; a lane's diff outside what it owns; an acceptance command running past the lane's minutes (killed); `spend`: a lane whose model-gateway ledger shows more tokens or USD than its budget, or a billed line whose spend cannot be read |
| `scripts/agent-egress.mjs` | The sandbox's one way out: anything but HTTPS `CONNECT` on 443 to a host on `sandbox.egress_allow` (no model provider is listed), past 4,000 tunnels or 4 GiB; `verdict` fails the run on any refusal or a missing log |
| `.github/workflows/agent-boundary.yml` | Runs `change` on every pull request and every review of one |
| `deploy.yml`, gate job | Runs `gather` and `range` on every commit since the last successful deployment, each against its own files and the pull request it was merged through — so the boundary holds whether or not branch protection requires `agent boundary` (the owner's setting: `owner-switches.md`) |
| `scripts/lanes/round-3.json` | The round's lane plan: each lane's role, branch, owned paths, order, gates and budget. ci validates it; an agent commit carrying `Agent-Lane: <id>` is refused outside that lane's paths |
| `.github/workflows/agent-sandbox.yml` | Runs one lane's acceptance from a manifest on the default branch, within the lane's budget, with `contents: read` and nothing else, under the `lane-egress` group the runner's firewall confines to loopback (DNS included) with `no_new_privs`, so the root-run egress proxy is its only route out; the verdict is taken in the same step after the group's processes are killed. ci's `scripts` job holds it to the sandbox rule |
| `qip-acceptance/tests/model_gateway_boundary.rs` | Platform code naming a model provider outside the declared adapter, a second `LanguageModel` implementation, a model invoked anywhere but `AgentRuntime::complete` (grant and budget first), the hosted adapter built outside the composition root, or the organisation convened before `qip-cost-router` places the decision (SEC-9078) |

All of it is tested by `node --test scripts/agent-guard.test.mjs
scripts/agent-lanes.test.mjs scripts/agent-egress.test.mjs` (CI's `scripts`
job) and `cargo test -p qip-acceptance --test model_gateway_boundary`, including a test that the
policy's role table equals every `.claude/agents/*.md` "Paths you may change"
line, so neither can widen alone.

## Marking agent work

An agent's commit carries `Co-Authored-By: … <noreply@anthropic.com>` (the
marker this repository's agents already write) and, from now on,
`Agent-Role: <role>` naming the `.claude/agents/` file it runs as. A lane
manifest lists the lane's role, its owned paths, its dependencies, its
acceptance commands and its budget — see `scripts/agent-lanes.mjs`'s header
for the shape. Commit the manifest to the default branch before dispatching
`agent-sandbox.yml` against a lane branch.

## Dispatch recipe for a metered lane (R12-CICD-9082)

Manifest `scripts/lanes/round-3.json`, lane `r3-agents-tooling` (role
`cloud-platform-engineer`, branch `ccr-dc3c4d84-dayxv0-r3-agents`), budget 240
minutes, USD 5 and 200,000 tokens. Its `owns` list holds `.worker-spend.jsonl`,
the root ledger that `scripts/model-gateway.mjs` writes and `.gitignore`
ignores; no role's "Paths you may change" names that root file, so
`agent-lanes.mjs validate` admits this one exact metering path and refuses any
other root file. On a lane branch such as `agent/r3-agents-tooling-spend` off
the default branch, commit the ledger with `git add -f .worker-spend.jsonl`
and push the branch. The recipe uses two ledger files:

- **Within budget**, committed as `.worker-spend.jsonl` on the lane branch:

  ```json
  {"agent":"r3-agents-tooling","billed":true,"model":"google/gemini-2.5-flash-lite","prompt_tokens":1000,"completion_tokens":1000}
  ```

  It spends 2,000 tokens and USD 0.0005, inside the 200,000-token and USD 5
  budget.
- **Over budget**, written outside the lane as `/tmp/over-spend.jsonl`:

  ```json
  {"agent":"r3-agents-tooling","billed":true,"model":"google/gemini-2.5-flash-lite","prompt_tokens":200000,"completion_tokens":12500000}
  ```

  It spends 12,700,000 tokens and USD 5.02, over both limits.

Run on the lane branch (the diff holds only `.worker-spend.jsonl`, or other
paths inside the lane's `owns`):

```sh
node scripts/agent-lanes.mjs validate --policy scripts/agent-policy.json \
  --manifest scripts/lanes/round-3.json
git diff --name-only origin/main...HEAD > /tmp/lane-changed.txt
node scripts/agent-lanes.mjs check-diff --policy scripts/agent-policy.json \
  --manifest scripts/lanes/round-3.json --lane r3-agents-tooling --files /tmp/lane-changed.txt
node scripts/agent-lanes.mjs spend --policy scripts/agent-policy.json \
  --manifest scripts/lanes/round-3.json --lane r3-agents-tooling --ledger .worker-spend.jsonl
node scripts/agent-lanes.mjs spend --policy scripts/agent-policy.json \
  --manifest scripts/lanes/round-3.json --lane r3-agents-tooling --ledger /tmp/over-spend.jsonl
```

The validate and check-diff commands exit 0, the spend command over the
committed ledger exits 0, and the spend command over the over-budget ledger
exits 1. Once the B20 protected patch in decision 33.55 is applied, dispatch
the lane with:

```sh
gh workflow run agent-sandbox.yml -f manifest=scripts/lanes/round-3.json \
  -f lane=r3-agents-tooling -f ref=agent/r3-agents-tooling-spend
```

A run with the within-budget ledger has the spend step green; a run whose
branch commits the over-budget ledger has it red.

## Signing your own protected changes

A change you push yourself, with no agent marker, that touches a protected
path needs either a person's approval of its head or every commit signed by a
key registered on your GitHub account as a **signing** key. GitHub's own
web-flow signature — on every commit made through the API or the web editor —
does not count, because an agent working through your token gets it too. A
one-time setup: `git config commit.gpgsign true` with an SSH or GPG key you
have added to GitHub as a signing key. The merge button's own commit is
exempt.

## Approving a protected change

A person reviews and approves the pull request's **current head**. A push
after the approval needs a fresh approval; a later plain comment does not
withdraw one; a request for changes does. Approvals by a `[bot]` account, a
login matching the agent patterns, or a reviewer without write access to the
repository do not count.

Since ADR 0124 §1 two protected shapes need no approval: the ADR index
(`docs/adr/README.md`) when the pull request *modifies* it, and a decision
record (`docs/adr/0*.md`) that the pull request *adds*. GitHub's file status
is what the guard reads, so an edit to an accepted ADR, a removed, renamed or
copied file, and a list of bare paths all still need a person; a rename is
judged on the path it left as well as the one it took, so a protected file
cannot leave its rule by being moved. The refusal names only the paths that
need a person. Every other protected path, every rule file included, keeps
the rule above. ADR 0124 §2 also records the owner's standing authorisation
for the agent to merge its own pull request once ci is green and every check
that needs a person has one; nothing here enforces that, and the limit below
still holds.

## What none of this can see — read before relying on it

- **An agent indistinguishable from its user, off the protected paths.**
  Every check keys on the markers in `agent_markers`: author or committer
  name or email, the co-author trailer, a `claude/` or `worktree-agent-`
  branch, and actor patterns (`*[bot]`, `claude*`). On a protected path, no
  marker is no longer enough — a person's signature or approval is required.
  Elsewhere, an agent that commits under its user's identity with no trailer
  is a person, and one dispatching with its user's token is a person to the
  dispatch check. An agent running on its user's machine with its user's
  signing key signs as that person. The durable fix is a distinct GitHub
  identity for agent sessions (a GitHub App or machine user) whose token
  cannot dispatch deploying workflows; that is a repository-settings act,
  not a file in this tree.
  **Since 2026-10-13 that gap is, for `dev`, the owner's chosen posture
  rather than an oversight.** The owner directed that the session operating
  `dev` on their behalf drive the deployment end to end, and it dispatches
  `infra.yml` (`diagnose`, `seed`, `apps`, `up`) through the owner's own
  GitHub identity, which the dispatch check admits as the owner. What bounds
  that is not the check: it is the workflow's own refusals (prod never, a
  live venue key never, a held slot never overwritten without `rotate`), the
  `agent boundary` check's demand for a person's approval of every
  protected-path change before it is merged, and `deploy.yml`'s re-check.
  A dispatch from an unmerged branch runs that branch's workflow with the
  infra identity before any person has approved it; the owner accepted that
  for `dev`, and no other environment is dispatched this way.
- **Whether `agent boundary` is a required check.** Branch protection is a
  setting this repository cannot commit. `deploy.yml`'s re-check is the half
  that holds without it: an unapproved protected change can be merged, and
  then cannot be deployed.
- **Merge commits** are exempt from the signature rule; one crafted through
  the git data API with content of its own passes as a merge.
- **Model access (SEC-9078).** Platform code: one route, pinned by
  `model_gateway_boundary.rs`; its scans read text, so a URL assembled at run
  time names no provider and `egress.rs` bounds where a configured address
  leads. Development agents: a lane in the sandbox cannot reach any model
  host. Outside the sandbox, `scripts/model-gateway.mjs` is the gateway the
  fleet worker calls through and nothing makes a direct provider call from a
  developer's machine fail. **Not enforced there.**
- **Egress and quota (SEC-9077).** Enforced in `agent-sandbox.yml` as above.
  An admitted tunnel is opaque and every allowed registry accepts uploads
  with a credential, which the sandbox holds none of but a lane's diff could
  carry; loopback stays open because tests bind ephemeral ports. The fleet's
  Cloud Run Job keeps its fixed, tested grants and its token/USD ceilings
  (ADR 0102), but its egress is not policy-limited. **Not enforced there.**
- **Session spend.** `agent-lanes.mjs spend` reads the gateway ledger; an
  agent session's own model use outside that gateway is in no ledger here.
