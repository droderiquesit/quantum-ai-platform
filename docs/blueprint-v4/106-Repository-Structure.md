# 106. Repository structure

> [Blueprint v4](README.md). Built today: one repository, 78 manifests. Authority: changes need the owner.

## Additions only

```
backend/crates/services/qip-dealdesk/     listing screen value finance diligence deal improve
backend/crates/services/qip-intake/       mail, files, extraction jobs   (I/O at the edge)
backend/crates/services/qip-language-providers/   existing; add vendor, files, caps
backend/crates/apps/qip-api/              new routes
frontend/portal/                          Today, Deals, Money, Machine
docs/blueprint-v4/                        this set, with tools/
```

No existing folder moves. Dependency direction stays as in the repository's boundary rules: the desk depends on core and events. Intake and gateway perform input and output and are therefore services, not libraries.

```mermaid
flowchart LR
  CORE[libs: core, events] --> DESK[qip-dealdesk]
  CORE --> INT[qip-intake]
  CORE --> GWY[qip-language-providers]
  DESK --> API[apps: qip-api]
  INT --> API
  GWY --> INT
  KER[qip-kernel] -. no link .- DESK
```

A test refuses any link between the desk and the kernel, and any network type in the desk.

## Protected paths

| Path | Who may merge changes |
|---|---|
| Limits, approval, identity, stop switch | Owner, separately from other changes |
| Tests' golden cases, holdout, CI workflows | Same |
| `.claude/hooks`, settings, role manifests | Same |
| `docs/adr`, earlier blueprints | Add only |

## Removal candidates

The seven crates of [document 101](101-Architecture-Decisions.md) P7, one change each: remove, run all checks, note the last commit that held it.

## One repository or several

One. A single developer with agents gains from one set of rules and one gate. Owned companies' code lives in **their own** repositories, because it is sold with them. Customer products get their own when they have customers.

## Documents

1.5 million words cannot be kept true. Proposal: keep decision records, runbooks and generated references; move the rest to an archive folder unchanged; and add a document only if someone needs it twice. This set follows its own rule badly at 117 files, because the brief asked for them. [Document 116](116-Master-Blueprint.md) is the one to keep current. The others are reference.

## Mission folders

Not created: folders for agents, companies, funds or quantum projects that do not exist. An empty folder is a promise.
