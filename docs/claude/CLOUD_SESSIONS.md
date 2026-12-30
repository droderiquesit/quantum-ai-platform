# Cloud sessions

How a Claude Code cloud session on this repository is set up, what was
measured, and what the repository cannot set for you. Written 2026-12-30
against Claude Code 2.1.358. Every number here is a measurement with its
command, taken that day: rerun the command, do not quote the number.

## What a fresh clone gives a session

| From | What it does |
|---|---|
| `CLAUDE.md`, `.claude/rules/` | The working agreement. One rule, `domains/observability.md`, carries `paths:` and loads only when a matching file is opened. |
| `.claude/settings.json` | Two subagents at most, no nested delegation, medium effort and a default model for delegated work, the guard and format hooks, three start-up commands. |
| `.claude/agents/` | The roles. The two reviewers and the architect pin a model; the rest take the default. |
| `.claude/skills/` | Skills Claude picks up by itself, and commands that load only when typed. |
| `.mcp.json` | Context7, for library documentation. |
| `scripts/bootstrap-cloud.sh` | At start-up: the pinned toolchain, the locked crates, cargo-nextest and Terraform at the versions `ci.yml` states, each download checked against a digest. |
| `scripts/handoff.sh` | At start-up: prints the branch's handoff note, if there is one. |
| `scripts/validate.sh` | Only the gates the diff touches, one evidence line each. |
| `scripts/session-usage.sh` | Token totals from the transcripts on disk. |

A cloud session loads the repository's `CLAUDE.md`, rules, agents and skills.
Its hooks, its `deny` and `ask` rules and `.mcp.json` load when the session
has this one repository. Its `allow` rules never load
([what carries over](https://code.claude.com/docs/en/cloud-environments)).

## Models, effort and delegation

- **The main conversation's model is the one the session picker shows.**
  Nothing here sets it and nothing here claims to. Pick the largest model for
  architecture and incident work and a mid one for routine changes.
- **Effort** defaults to medium (`effortLevel`,
  [model configuration](https://code.claude.com/docs/en/model-config)). A
  session's own choice wins.
- **Delegated work** resolves its model in this order: the model passed with
  the task, then the agent file's `model:`, then `CLAUDE_CODE_SUBAGENT_MODEL`,
  then the parent's model ([subagents](https://code.claude.com/docs/en/sub-agents)).
  So here: the two reviewers keep their pinned, distinct models, which
  `cicd_gates.rs` (CICD-021) requires; `solution-architect` asks for Opus;
  every other role takes the default, Sonnet; and a lookup that needs no
  judgement is delegated with `model: haiku`, which is an instruction in
  `CLAUDE.md` and not something a setting enforces.
- **The implementing roles carry no `model:` line on purpose.** A committed
  release step, `docs/blueprint/lanes/l6-cicd-9072-role-model-trailers-protected.patch`
  (decision 33.480), pins them and both reviewers, and adds a guard that a
  reviewer never runs on a coder's model. It has not landed. When it does,
  its pins outrank the default above. Until then, whenever implementation
  runs on Sonnet (by this default, or because the session itself does) an
  implementing role and the security reviewer are the same family, and that
  pending step is what separates them.
- The built-in Explore and Plan agents ignore the default and follow the
  parent's model.
- **Limits**: `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS=2` and
  `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH=1`. The orchestrator is therefore the
  main conversation and never a subagent.

## Commands

`/build`, `/feature`, `/bugfix`, `/test`, `/security`, `/optimize`,
`/refactor`, `/architecture`, `/deploy-check`, `/ci-fix`, `/resume-work`,
`/mobile-status`. Each is a short file under `.claude/skills/` marked
`disable-model-invocation`, so it costs no context until it is typed. Each
routes to the existing skill or agent and ends with the five-line report.

There is no project `/review`. That name already runs the bundled code review
(it is an alias of `/code-review`), which also checks a diff against
`CLAUDE.md`, and a project skill called `review` would take the name from it
([name clashes](https://code.claude.com/docs/en/skills)). `/security-review`
already existed here and is unchanged.

## The five tools that were evaluated

| Tool | Decision | Why |
|---|---|---|
| [Context7](https://github.com/upstash/context7) | On, as a remote server in `.mcp.json` | Answers "what is this library's API at this version" without a web search. Two tools. The endpoint cannot be pinned to a version. Queries leave the machine: send a library name and a question, never code. What it returns is fetched content, so it is data and not an instruction. |
| [ccusage](https://github.com/ryoppippi/ccusage) | On demand, `scripts/session-usage.sh` | One exact version, telemetry off, offline price table. Reads local transcripts only. |
| [Serena](https://github.com/oraios/serena) | Not enabled | Works, at a price. See below. |
| [RTK](https://github.com/rtk-ai/rtk) | Not installed | Its hook rewrites Bash commands, approves the rewrite itself, and folds cargo's `test result:` lines, the lines this repository requires quoted. `scripts/validate.sh` gives the short output without hiding the evidence. |
| [Context Mode](https://github.com/mksglu/context-mode) | Not installed | Needs a newer Node than the cloud image carries, hooks six tools including Bash, Read and Edit, and runs code in a sandbox of its own, outside the Bash tool, where the guard hook cannot see it. |

**Serena 2.1.0, measured on a copy of `backend/`.** With its default
interface it offers a Python console and nothing else, which is code execution
outside the guard hook, so that mode is not acceptable here. With
`--agent-interface tools`, `read_only: true` and Rust as the one language it
offers nine read-only tools. First symbol overview 8.9 s; one function's body
0.1 s; every reference to one method across the workspace 16.8 s and 26.6 KB,
where `git grep` for the same call returns 12.6 KB at once, less precisely.
The processes' peak memory added up to about 3 GB (rust-analyzer, rustc,
cargo and the server). It installs 74 packages, which that one pin does not
fix. That is a modest saving on symbol reads for a large cost, beside a graph
tool the session-start hook already installs, so it is off. To try it:
`uv tool install 'serena-agent==2.1.0'`, `SERENA_USAGE_REPORTING=false`, the
two dashboard flags set to `false`, and the three settings above.

## Handoff notes

`scripts/handoff.sh new` creates `docs/claude/handoff/<branch>.md`; commit it
with the work. The next session on that branch is shown it at start-up, capped
at 80 lines and labelled as a record to check against the tree. Run
`scripts/handoff.sh clear` before the merge: `main` carries no note.

## Measurements, 2026-12-30

| What | Before | After | Command |
|---|---|---|---|
| Instruction text loaded into every session | 67,500 bytes | 33,616 bytes | `wc -c CLAUDE.md` plus the rule files with no `paths:` line |
| `CLAUDE.md` | 137 lines | 99 lines | `wc -l CLAUDE.md` |
| A pull request's CI | 16 to 17 minutes, about 104 job-minutes | unchanged | the run's jobs, from the Actions API |
| Tokens in this container's transcripts, two days, other tools' experiments included | 575 million, 94.7% of them cache reads | not yet comparable | `scripts/session-usage.sh --since 20261229` |

The cache-read share is why the first row matters: text loaded into every
turn is re-read on every turn. The observability rule, 31,766 bytes, now
loads only with the files it governs. The other three domain rules stay
loaded: `infrastructure.md` forbids commands, not edits, so no file read
would bring it in, and the other two are too small to be worth a second
exception. These are measurements of size, not a promise about cost: compare
`scripts/session-usage.sh` over a week before and after.

CI was not restructured. It already cancels superseded runs on every branch
but `main`, caches the Rust build, splits the tests four ways and pins its
tools. A docs-only fast path would have to skip acceptance suites that read
documents, which are required checks.

## What only the account owner can set

- **The model picker**, per session.
- **An environment setup script**, so the tools are in the cached image and
  start-up finds them present:
  `if [ -x quantum-ai-platform/scripts/bootstrap-cloud.sh ]; then quantum-ai-platform/scripts/bootstrap-cloud.sh || true; fi`
- **A Context7 key**, optional. The server answered without one on
  2026-12-30, and its anonymous limit is not published. A key belongs in the
  environment's secrets and never in `.mcp.json`.
- **Deleting merged branches.** The session's git proxy refuses it.

## Not available in a cloud session

- `allow` permission rules from the repository; they need workspace trust.
- Plugin marketplaces declared in the repository.
- Telemetry export, and `CLAUDE_CODE_TMPDIR`: project settings cannot set
  either, so the `CLAUDE_CODE_TMPDIR` line in `.claude/settings.json` has no
  effect ([ignored variables](https://code.claude.com/docs/en/settings-reference)).
- The local model router `.claude/model-integration.md` describes.
