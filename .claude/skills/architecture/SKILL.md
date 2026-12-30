---
name: architecture
description: Decide whether a proposed change fits the architecture and whether it needs a decision record.
argument-hint: "[the proposal]"
disable-model-invocation: true
---

# Architecture

**Trigger** — A change would cross a crate boundary, add a dependency, change a contract, or reopen a standing decision.

**Outcome** — A verdict against the existing decisions, and an ADR claimed if one is needed.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Follow the `architecture-review` skill. Read the ADRs the proposal touches before forming a view: `docs/adr/README.md` is the index.
2. Answer the five questions of `.claude/rules/10-product-direction.md`, in order.
3. If an ADR is needed: re-read the index, claim the number in `docs/adr/README.md` in its own commit, and only then write the body. Six lanes once wrote the same number on one day.
4. For design work, the `solution-architect` agent. It proposes; it does not implement.

## On failure

A proposal that needs a live-order path, or weakens a paper-trading layer, is refused here and not designed around.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
