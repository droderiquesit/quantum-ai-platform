# 94. Development efficiency

> [Blueprint v4](README.md). Built today: `CLAUDE.md`, settings, agents, skills, hooks, `scripts/bootstrap-cloud.sh`, `scripts/validate.sh` all exist. Authority: tooling proposals.

## Goals and how each is met

| Goal in the brief | Means |
|---|---|
| Low token consumption | One task a session, short instructions |
| Minimal manual intervention | Hooks and checks run by themselves; the owner reads ten lines |
| Fast development | Tiered checks, one branch per task |
| Persistent repository configuration | Rules, skills and hooks live in the repository |
| Automated validation | `scripts/validate.sh`, then the full gate |
| Cross-session continuity | Handoff note on the branch |
| Economical AI model selection | Table at the end |

## Where the effort goes now

Measured in the repository's own notes: the first request of a session carries 117,072 tokens. A role-based helper starts at about 20,000 and a general one at 84,000. In one two-day period 575 million tokens were used, 94.7% of them repeated reading from cache. The conclusion is plain: **long sessions with large context are the cost, not the writing.**

| Lever | Expected effect |
|---|---|
| One task per session, ended at the merge | Largest |
| Root instructions under 8 KB, domain rules loaded by path | Large; every request pays for them |
| Fewer connected tools per session | Large. Travel, design and similar connectors add tool lists that this project never uses |
| Role helpers instead of general ones, at most two | Medium |
| Small checks first, full gate once | Minutes |
| Ask for diffs and evidence lines | Small |

## Files

| Asked for | State | Proposal |
|---|---|---|
| `CLAUDE.md` | Exists, imports four rule files | Cut to purpose, commands, five rules, links |
| `.claude/settings.json` | Exists with deny list | Keep |
| `.claude/agents/` | 13 roles | Cut to those used in the last 60 days |
| `.claude/skills/` | 20 skills | Below |
| `.claude/hooks/` | Guard and session hooks | Keep; they protect |
| `scripts/bootstrap-cloud.sh` | Exists, ready in about 1 second when cached | Keep |
| `scripts/validate.sh` | Exists, runs only touched gates | Keep; add a tier for documents |

## Tools

Verdicts from the repository's own trials, plus this review. Current cloud compatibility was checked there, not repeated here.

| Tool | Verdict |
|---|---|
| Context7 | Keep, about 6 KB |
| ccusage | On demand |
| Playwright | Keep for the portal |
| GitHub Actions | Keep |
| RTK | Rejected: approves its own rewrites and folds away test evidence |
| Context Mode | Rejected |
| Serena | Off: about 3 GB of memory |
| Semgrep | No: CodeQL covers it |
| Lefthook | No: existing hooks cover it |

## Commands

Twenty-seven commands do not need twenty-seven skills, since each description costs tokens in every session. **Two families:** those that change the repository are skills. Those that ask the running platform something belong in the portal, with one skill that queries the API.

| Command | Meaning | Form |
|---|---|---|
| `/build`, `/feature`, `/bugfix`, `/test`, `/security`, `/optimize`, `/architecture`, `/resume-work` | Development | Exist |
| `/review` | Independent review | Built into the tool; not duplicated |
| `/research` | One question, budget, sources | New skill |
| `/evolve` | Weekly removal and improvement proposal | New skill |
| `/health`, `/cost`, `/status` | State, spend, open work | One new skill, `/status`, with a word after it |
| `/risk`, `/portfolio`, `/accounts`, `/data`, `/agents` | Read the platform | Same skill: `/status risk` |
| `/acquisitions`, `/deals`, `/valuation`, `/financing`, `/investors`, `/lenders`, `/companies`, `/operations` | Read the deal desk | Same skill: `/status deals` |

If the owner prefers separate names, each can be a two-line alias. Aliases should be added when the endpoint behind them exists. A command that answers "not built" is noise.

```mermaid
flowchart LR
  PH[Phone] --> S[One session, one task]
  S --> B[Branch]
  B --> V[validate.sh: touched gates]
  V --> CI[Full gate once]
  CI --> SUM[Ten-line summary] --> PH
  S -->|unfinished| HN[Handoff note]
```

## Model choice

Small model for lookups and mechanical edits, middle for normal changes, large for design, money code and review. The weekly plan limit is a budget like any other: the largest task goes first in the week.

## Cross-session continuity

State lives in the branch and its handoff note, not in chat. For this blueprint it is [next-session.md](next-session.md).
