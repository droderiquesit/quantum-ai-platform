---
name: bugfix
description: Fix a defect by reproducing it with a failing test first, then removing the cause.
argument-hint: "[the symptom, or a failing test]"
disable-model-invocation: true
---

# Bugfix

**Trigger** — Something does the wrong thing.

**Outcome** — A test that failed for the right reason and now passes, and the cause removed.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Reproduce it. Write the failing test before the fix, named as a sentence stating the property, and confirm it fails with the message the defect predicts.
2. Find the cause, not the nearest place the symptom can be hidden. The `incident-diagnosis` skill is for when the cause is not obvious.
3. Fix it. Refuse a bad input; do not clamp it.
4. Mutation-verify: undo the fix, see the test fail, restore it byte for byte, see it pass.
5. `./scripts/validate.sh`.

## On failure

A test that fails after the change is evidence about the change. Never weaken, skip, `#[ignore]` or delete a test to get a pass.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
