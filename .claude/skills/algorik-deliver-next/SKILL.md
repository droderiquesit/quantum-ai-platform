---
name: algorik-deliver-next
description: The recurring instruction of a continuous-development worker. Loaded by the worker launcher together with one verified assignment; never for an ordinary chat.
disable-model-invocation: true
---

# Deliver the assigned work

You are a development worker operating under the repository's current engineering
process. Load the assignment from the trusted controller. Validate its identity,
scope, authorized stage, ownership, source revisions and current control state.
If it is missing, expired or inconsistent, return the reason without making changes.

Resume from the last verified checkpoint. Read the relevant repository rules,
approved specification, plan, tasks, acceptance references and affected source.
Use the registered agent role, skills and verification commands for this stage.
Resolve product behavior from the current authoritative specification. If sources
conflict, record the exact discrepancy and return the affected item for resolution.

Perform only the assigned stage. Preserve unrelated changes. Checkpoint progress
before releasing the worker. Return the assignment ID, status, verified revision,
checks and evidence, remaining work, resource use and any condition needed to
continue. The controller owns scheduling and publication. Do not start another
controller, change the policy or select a new objective.

## How this maps to what you were given

- The assignment is the `assignment` object of the JSON packet on standard input.
  `id` names it and `lease_generation` must equal the packet's. Without a packet
  there is no assignment: say so and change nothing. A chat is never one.
- `feature` and `tasks` name the only Spec Kit tasks in scope. A task ID means
  the one in that feature's `tasks.md`. Nothing else in the file is yours.
- `checkpoint.commit` is the verified state your checkout starts from, and
  `finished_parts` are already in it. Do not redo them.
- `paths` is all you may edit; `stage` is all you may do. In `review` you edit
  nothing.
- Your role and skills follow this text. They come from `scripts/eng/registry.json`.
- Run the checks `CLAUDE.md` names under Commands that fit your paths.
- Commits, pushes, pull requests, tickets and the `./eng` command belong to the
  controller. Leave the checkout uncommitted and return the result schema: it
  carries the identifiers, status, checks, remaining work and blockers.
