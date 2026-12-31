# The autonomous delivery workflow

How a stated outcome becomes verified change. Driven by
`.claude/agents/chief-orchestrator.md`.

## Starting it

```
Act as the chief orchestrator (.claude/agents/chief-orchestrator.md) and
deliver: <the outcome, in one sentence>. Follow the vision-to-plan skill, then
implement, and stop only on a genuine blocker.
```

The orchestrator is the main conversation, not a subagent. Until 2026-12-30
this said "use the chief-orchestrator agent", which starts it as a subagent;
`.claude/settings.json` now turns nested delegation off
(`CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH=1`), and an orchestrator that cannot
delegate does every specialist's job itself. `claude --agent
chief-orchestrator` starts a terminal session in the role directly.

## The loop

```
   interpret ──► inspect ──► assumptions, risks, criteria
        │                              │
        ▼                              ▼
   task graph ──► assign ──► parallel where independent
        │                              │
        ▼                              ▼
   integrate in dependency order ──► run the gates
        │                              │
        │                              ▼
        │                        independent review
        │                              │
        └────── repair and re-run ◄────┘
                       │
                       ▼
        docs and ADRs ──► learnings ──► evidence report
```

## Parallelism

At most two specialists run beside the orchestrator at a time
(`CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS=2`). Wider work is split across
sessions, each on its own branch, not across more subagents in one.

Independent work runs concurrently; dependent work does not. The rule that
matters: **two agents must never hold the same file.** Each brief names its own
allowed paths *and* the paths other agents hold, so each knows what not to
touch. This is the failure mode that costs most — overlapping edits destroy
work that then has to be redone, and the loss is discovered late.

## Gates

Applied by risk, not by ritual. Every gate that applies runs; every gate
omitted is named with its reason.

| Gate | Command |
|---|---|
| Build | `cd backend && cargo build --workspace` |
| Format | `cd backend && cargo fmt --all --check` |
| Lint | `cd backend && cargo clippy --workspace --all-targets` |
| Unit + integration | `cd backend && cargo test --workspace --no-fail-fast` |
| Contract / acceptance | `cd backend && cargo test -p qip-acceptance` |
| Dependency policy | `./scripts/check-dependencies.sh` |
| Secrets | `./scripts/check-secrets.sh` |
| Infrastructure | `terraform fmt -check`, `terraform validate` |
| Frontend | `npm run lint`, `npm run build` |
| Hooks | `python3 .claude/hooks/test_hooks.py` |
| Everything | `make check` |

## When the loop may stop

Only on satisfied acceptance criteria, or a genuine blocker: missing
credentials, missing authority, external coordination, or a material product
decision.

**Not blockers.** Failing tests, lint errors, compile errors, merge conflicts,
implementation defects, and a subagent that died mid-task. A dead subagent's
work is in the tree; finish it or park it on a WIP branch, but never discard it
and never leave the tree broken.

## The evidence report

Every run ends with:

1. What was asked, restated as something checkable.
2. What changed, as what the system now does or refuses that it did not.
3. Files created and modified.
4. Commands executed, with quoted output for each gate.
5. Gates skipped, each with its reason.
6. Assumptions made, and how to reverse them.
7. Risks and residual uncertainty.
8. Remaining work and its owner.
9. The rollback plan.

A report that omits a failure is not an optimistic report. It is a false one,
and every decision made downstream of it inherits the error.
