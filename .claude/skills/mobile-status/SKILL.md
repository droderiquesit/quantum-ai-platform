---
name: mobile-status
description: Report where the work stands in five short lines, and refresh the handoff note.
disable-model-invocation: true
---

# Mobile status

**Trigger** — The user wants the state of the work on a small screen.

**Outcome** — Five lines, and a handoff note that matches them.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Gather: the branch and `git status -sb`; commits since `origin/main`; the open pull request and its check runs; the last `./scripts/validate.sh` result, if it ran in this session.
2. Update the note: `scripts/handoff.sh new` prints its path. Fill in objective, done, decisions, outstanding, validation, paths, blockers, next action. State only: no credentials, no account identifiers, no transcript, no private reasoning.
3. Reply with the five lines and nothing else. No file contents, no logs, no tables.

## On failure

Never report a gate as passing from memory. If it did not run in this session, the TESTS line says `not run`.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
