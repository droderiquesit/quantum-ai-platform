---
name: deploy-check
description: Say whether a change is ready to deploy, gate by gate. It never deploys.
argument-hint: "[environment]"
disable-model-invocation: true
---

# Deploy check

**Trigger** — Someone asks whether something can ship.

**Outcome** — A verdict per gate with its evidence, and the rollback plan.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Follow the `release-readiness` skill.
2. Read the check runs of the exact commit: `gh api repos/{owner}/{repo}/commits/<sha>/check-runs`. `sast` runs on `main` only, so a green pull request says nothing about it.
3. State what deploys by itself: `deploy.yml` deploys `dev` after `ci` succeeds on `main`. `prod` is refused by `deploy.yml` and by `infra.yml` on every trigger.
4. Stop at the verdict. An agent never dispatches `deploy.yml`, `infra.yml`, `fleet.yml`, `image.yml`, `vendor.yml`, `branch-cleanup.yml` or `drift.yml`.

## On failure

A gate that did not run is not a gate that passed. Report it as not run.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
