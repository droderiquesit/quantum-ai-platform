---
name: ci-fix
description: Find why a CI run failed, reproduce it locally, and fix the cause.
argument-hint: "[pull request number | run id]"
disable-model-invocation: true
---

# CI fix

**Trigger** — A check run is red.

**Outcome** — The failing command reproduced locally, the cause fixed, and the same command passing.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. List the failed check runs and the failed step of each with `gh api`. Read the job log filtered to the error, not the whole log.
2. Run the same command the job runs (`.github/workflows/algorik-ci.yml` states it). `./scripts/bootstrap-cloud.sh` installs the pinned tools the job uses.
3. Find the cause with the `incident-diagnosis` skill when it is not plain from the error.
4. Fix the cause, then run the command again and quote its result line.
5. `agent boundary` is red on any agent change to a protected path until a person approves it; that is the check working. `a changed rule is cited` reads the pull request body.

## On failure

Never skip, disable or quarantine a test, never push an empty commit and never close and reopen a pull request to get a green run.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
