# Documentation map

This is the front door to the documentation. Every folder has its own README
that lists what is inside it. Read the map first, then the folder you need.

## Start here

1. [`blueprint/README.md`](blueprint/README.md) — the blueprint of record
   (Master Blueprint v14.0, which sets a real-money target and carries v13.0,
   v12.0 and GCP v3.0), its source hashes, the requirement register and the
   rendered views.
2. [`blueprint/components/README.md`](blueprint/components/README.md) — what is
   built, what is missing, delivery phases 0 to 18 and the backlog.
3. [`MASTER_ROADMAP.md`](MASTER_ROADMAP.md) — the phases of work that take the
   register to COMPLETE.
4. [`architecture/README.md`](architecture/README.md) — how the system fits
   together and the guarantees the code enforces.
5. [`adr/README.md`](adr/README.md) — why it fits together that way.
6. [`operations/README.md`](operations/README.md) — runbooks for what actually
   happens, and [`ops/README.md`](ops/README.md) — operator, security and
   policy pages.
7. [`developer/README.md`](developer/README.md) — how to work on the platform.

## Folders

| Folder or page | What it holds |
|---|---|
| [`blueprint/`](blueprint/README.md) | Blueprint sources and hashes, requirements and assessment JSON, rendered views, gap analysis, dated owner decisions and lane records |
| [`blueprint-v4/`](blueprint-v4/README.md) | Advice, not in force: the independent review of 2026-12-30. What was taken from it is in v14.0 §75 |
| [`blueprint-v4-second-review/`](blueprint-v4-second-review/README.md) | Advice, not in force: a second review of the same brief, made apart from the first. Nothing in it has been accepted yet |
| [`architecture/`](architecture/README.md) | The shape of the system, its stages, crates and structural guarantees |
| [`adr/`](adr/README.md) | Numbered architecture decisions, one file each, with status |
| [`operations/`](operations/README.md) | Runbooks for operating the platform |
| [`ops/`](ops/README.md) | Operator runbook, policies, observability, security, game days and records |
| [`security/`](security/README.md) | Threat model and credential handling |
| [`product/`](product/README.md) | Vision and non-functional requirements |
| [`performance/`](performance/README.md) | Performance and cost budgets |
| [`implementation/`](implementation/README.md) | Historical adoption roadmap record |
| [`developer/`](developer/README.md) | Conventions, tests and how to add a stage |
| [`claude/`](claude/README.md) | How the working rules and agent workflow fit together |
| [`plan/`](plan/README.md) | Instruction-precedence and orchestration policies |
| [`MASTER_ROADMAP.md`](MASTER_ROADMAP.md) | The ordered phases, including the v13.0 phases and the live-capital owner decision |
| [`SYSTEM_MAP.md`](SYSTEM_MAP.md) | Where each kind of thing lives in the tree |
| [`api-service-inventory.md`](api-service-inventory.md) | Every API service and its owner |

## How this tree stays clean

- **One front door.** A new documentation folder gets a `README.md` and a row
  in the table above.
- **Generated views are never edited.** Edit `blueprint/requirements/*.json`
  and `blueprint/assessment/*.json`, then run `qip blueprint render`. Check
  with `qip blueprint check`.
- **Dated records are history.** Owner decisions, lane results and dated
  briefs are not rewritten when code changes. Add a new record instead.
- **Links are checked.** `documentation.rs` checks that every internal link in
  `docs/**` and `ops/**` resolves, and `architecture_memory_index.rs` checks
  the blueprint source hash table and the ops index.
- **The paper-trading boundary is absolute.** No document here enables live
  orders, real money movement or external action.
