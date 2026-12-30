---
name: refactor
description: Restructure code without changing what it does.
argument-hint: "[what to restructure]"
disable-model-invocation: true
---

# Refactor

**Trigger** — The code is right and its shape is wrong.

**Outcome** — The same tests passing on the new shape, with no assertion edited.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Run the affected tests first and keep the counts. A refactor that starts from red proves nothing.
2. Move in small steps that each compile. Keep behaviour changes out; a defect found on the way is a separate commit.
3. A public contract, a crate boundary or an event shape is not a refactor. That is the `architecture-review` skill.
4. Run the same tests again. The counts match and no test file changed, or the change is not a refactor.
5. `./scripts/validate.sh`; clippy at zero warnings.

## On failure

If a test must change for the suite to pass, stop: the behaviour changed. Say which and why.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
