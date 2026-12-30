---
name: feature
description: Deliver one feature slice end to end, from the plan through the code, its tests and the gates.
argument-hint: "[the outcome, in one sentence]"
disable-model-invocation: true
---

# Feature

**Trigger** — A new behaviour is wanted.

**Outcome** — The behaviour, its tests, and the evidence that the gates it touches pass.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Restate the outcome as something checkable. If the restatement and the request differ, say so before writing code.
2. If it crosses a crate boundary, adds a dependency or changes a contract: the `architecture-review` skill first. If it has more than one step: the `vision-to-plan` skill.
3. Implement with the `implement-slice` skill, under the domain rule for the paths touched.
4. Prove the tests with the `test-change` skill: every new test is mutation-verified.
5. `./scripts/validate.sh`, then `make check` before a pull request.

## On failure

If the work appears to need a live-order path, stop and ask. That request has never yet been legitimate.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
