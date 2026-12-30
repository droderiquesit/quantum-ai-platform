---
name: optimize
description: Make something faster or cheaper, on a measurement taken before and after.
argument-hint: "[what is slow, and how it was measured]"
disable-model-invocation: true
---

# Optimize

**Trigger** — A cost or a latency is too high and there is a number to prove it.

**Outcome** — A committed measurement before and after, and no guarantee traded away silently.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Measure first, and commit the measurement. No number, no optimisation.
2. Change one thing. Measure again with the same command.
3. If the change weakens a guarantee in exchange for speed, say so in the diff, or do not make it (`.claude/rules/10-product-direction.md`, question 4).
4. `tokio` stays off the decision core and the cell's pass unless a committed measurement justifies it (ADR 0109).
5. `cd backend && cargo test -p qip-acceptance --test performance --test tick_replay`, then `./scripts/validate.sh`.

## On failure

A change that does not move the number is reverted, not kept as a tidy-up.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
