---
name: mobile-status
description: Report where the work stands in five short lines. Changes nothing.
disable-model-invocation: true
---

# Mobile status

**Trigger** — The user wants the state of the work on a small screen.

**Outcome** — Five lines. No file is written and nothing is committed or pushed: a status check that pushed would start a full CI run each time it was asked.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Gather: the branch and `git status -sb`; commits since `origin/main`; the open pull request and its check runs; the last `./scripts/validate.sh` result, if it ran in this session; `scripts/handoff.sh show`.
2. If work is unfinished and the handoff note is missing or no longer matches the tree, say so in NEXT ACTION. Writing the note is part of stopping the work, with the commit that holds the work, not part of this command.
3. Reply with the five lines and nothing else. No file contents, no logs, no tables.

## On failure

Never report a gate as passing from memory. If it did not run in this session, the TESTS line says `not run`.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
