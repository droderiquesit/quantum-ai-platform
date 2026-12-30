# Components, plan and backlog

Where development stands and what to do next. The governing blueprint is
[v14.0](../source/algorik-master-blueprint-v14.0.md), §73 to §76.

| Page | Answers |
|---|---|
| [backlog.md](backlog.md) | What do I do next? |
| [delivery-plan.md](delivery-plan.md) | Phases 0 to 18: order, exit lines, rollback |
| [inventory.md](inventory.md) | Every component, its status and next task |
| [gap-matrix.md](gap-matrix.md) | What is missing, by domain and by engine |
| [dependency-graph.md](dependency-graph.md) | What needs what |
| [register.json](register.json) | Every field for every component. Large: query it, do not read it whole |
| [plan.json](plan.json) | The hand-kept part: engine, phase, planned capabilities, next tasks, backlog |
| [test-evidence.json](test-evidence.json) | The last full test run somebody read: its commit and its summary line |

## How it is kept true

`qip blueprint render` (`cd backend && cargo run -p qip-cli -- blueprint render --root ..`)
rebuilds every page from the Cargo manifests, the agent manifests, Terraform, the
workflows and the requirement register. `qip blueprint check` fails when a page is
stale, and so does the acceptance suite. Edit `plan.json`; never edit a page.

## What a status means

| Status | Rule |
|---|---|
| Planned | No code |
| Designed | A manifest or page exists and nothing implements it |
| Implemented | Code and tests exist, and no binary reaches it, or it has never been applied |
| Partially implemented | It runs, and requirements that cite it are open |
| Integrated | A binary reaches it and no requirement that cites it is open |
| Tested | Integrated, and the recorded full run, whose commit the inventory names, passed. Later commits are not covered |
| Blocked | Every open requirement waits on the owner or an outside act |
| Operationally validated, or ready for production | Never granted by the script. Nothing is deployed |

A citation decides which requirements belong to a component, so a requirement
whose evidence names several crates counts against each of them.
