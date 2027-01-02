# PEOS Quantum AI — working agreement

Multi-regional AI and quantum research platform for investment decisions.
**Strictly paper trading. It never submits a live order.**

@.claude/rules/00-enterprise-governance.md
@.claude/rules/01-security-and-safety.md
@.claude/rules/02-change-management.md
@.claude/rules/10-product-direction.md

## What this is

A Rust workspace that senses markets, reasons about them with a panel of
agents, sizes positions, executes against a simulator, and scores itself
afterwards. Eight stages run in one cycle: SENSE, UNDERSTAND, DISCOVER,
REASON, SIMULATE, DECIDE, ACT, LEARN — count them, because this sentence said
"Seven" until 2026-09-06 while listing all eight, and it is the first thing
every agent reads. `sed -n '/pub enum Stage/,/^}/p'
backend/crates/runtime/qip-kernel/src/cycle.rs` is the check.

Intended users are the research and risk desk running it — not external
customers. The business outcome is a decision loop whose every step is
reproducible and attributable after the fact.

**Non-goals.** Live order submission. Retail distribution. A trading venue. A
general-purpose ML platform. Beating a benchmark is not a goal of the software;
being able to say precisely why it did what it did is.

## Stack and layout

- **Rust 2024**, one workspace under `backend/`, crates in
  `backend/crates/{libs,services,runtime,apps,edge,tests}`.
- **Next.js + TypeScript** in `frontend/`, **Google Cloud** by Terraform in
  `infrastructure/` (each has its own `CLAUDE.md`), **GitHub Actions** in
  `.github/workflows/` (`algorik-verify` in `algorik-ci.yml` is the gate).
- **Quantum path**: QAOA against `SimulatedProvider`; no job goes to a vendor.

## Commands

```
./scripts/validate.sh   # only the gates the diff touches, evidence lines only
make check      # fmt-check, lint, test, deps, secrets — the gate
make all        # check + build + audit + sbom + infra
cd backend && cargo test --workspace --no-fail-fast   # --no-fail-fast matters
cd backend && cargo clippy --workspace --all-targets  # must be zero warnings
./scripts/check-dependencies.sh           # must say "all permitted"
./scripts/check-secrets.sh                # must say "nothing found"
```

## The engineering engine

`./eng` runs unattended development: queue, leases, workers, review, publish,
cleanup, release rehearsal. `./eng --help` lists it; `scripts/eng/policy.json`
holds every limit. It ships paused, with cleanup in preview and live delivery
off. Its continuous service wakes on GitHub's schedule, never from a chat:
`./eng continuous status`, switches and recovery in `scripts/eng/CONTINUOUS.md`.
Opening a session starts and claims nothing. A session may read and dry-run it
(`status`, `doctor`, `verify affected`); starting work and spending tokens are
the owner's call. After the owner's one `backlog-start` it works through every
planned ticket and merges what is reviewed and green. Starting a delivery
objective also turns on cleanup of its own merged branches unless held. Give
each parallel Spec Kit session its own `SPECIFY_FEATURE_DIRECTORY` and set
`SPECIFY_FEATURE_NO_PERSIST=1`; the constitution is a draft the owner has not
ratified.

## Principles

1. **Say why.** Doc comments and commit messages name the failure the code
   prevents. A comment restating the code is worse than none.
2. **Refuse rather than guess.** Validate inputs; do not clamp them. A value
   silently corrected is a caller bug that survives.
3. **Fail closed.** Every safety default is the restrictive one, and a
   configuration that would relax it stops the process rather than lowering it.
4. **Make it structural.** A guarantee the type system holds beats one a
   runtime check holds, which beats one a comment asserts.
5. **Compute a classical baseline every time** a quantum path runs (ADR 0006).
6. **Bill what ran, not what was planned.** Two independent claims about the
   same fact will disagree, and the louder one will be wrong.

## Token Efficiency

- Keep responses concise and technical.
- Search before reading entire files.
- Read only relevant code sections.
- Avoid repeating previously established context.
- Return changed code or diffs when sufficient.
- Filter logs for relevant errors and warnings.
- Summarize successful command output.
- Run targeted tests before full test suites.
- Avoid unnecessary subagents and parallel agents.
- Exclude generated files, dependencies and build artifacts from routine exploration.
- Reuse existing analysis when still valid.
- Avoid unnecessary documentation generation.
- Preserve validation and correctness.

## Sessions: agents, cloud and mobile

- One primary agent, two subagents at most, none delegating. Delegate to a role
  in `.claude/agents/`: the general-purpose agent loads every connected tool at
  each start. Never pass a role a model; a broad lookup takes `model: haiku`.
- Unfinished work goes in the branch's handoff note (`scripts/handoff.sh`):
  state only, no credentials, transcript or private reasoning.
- Finish with five short lines: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION.
  No whole files, no long logs; quote the line that is the evidence.
- Context7: send a library name and an API question, never this repository's code.

## Where the rest lives

- Definition of Done — `.claude/rules/02-change-management.md`: every gate
  that applies ran and its evidence is quoted; one that did not run is named.
- Rules — `.claude/rules/`. `domains/observability.md` loads only when a file
  in its `paths` is opened: read it before changing one from the shell.
- Agents — `.claude/agents/` · Skills — `.claude/skills/` · Cloud sessions,
  tools and measurements — `docs/claude/CLOUD_SESSIONS.md`
- Layout and counts (`REPO_MAP.md`), the delivery loop, the six-level map — `docs/claude/`

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

Rules:
- When graphify-out/graph.json exists, run `graphify query "<question>"` before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. Read raw files only for lines the graph or an earlier read already located. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<node>"` for one node and its connections. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Name a node for `path` and `explain` as `<repo-relative path>::<Name>`, as in `graphify explain "backend/crates/services/qip-risk-engine/src/autonomy.rs::AutonomyController"`. A bare name is refused as ambiguous for most well-connected symbols here, because common names repeat across files and many symbols also have a file-less concept node of the same name, so it costs a call that answers with nothing but the candidates' paths and ids. If the scoped form is still ambiguous, pass one of those ids.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- graphify-out/GRAPH_REPORT.md is about 0.6 MB here, so never read it whole. Grep it for one section, and only for broad architecture review or when query/path/explain do not surface enough context.
- Do not run `graphify update .` after an edit. It takes one to three minutes here, and `.claude/hooks/graphify-refresh.py` already runs it in the background at session start and after every turn that changed the checkout. Run it yourself only when a question later in the same turn depends on code you just changed.
- graphify-out/ is gitignored and rebuilt locally. `.graphifyignore` keeps archived, vendored and binary files out of it, so the graph not knowing a name is no proof the repository lacks it.
