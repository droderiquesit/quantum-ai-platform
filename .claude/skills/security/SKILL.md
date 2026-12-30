---
name: security
description: Check a change for security and safety, including the paper-trading boundary.
argument-hint: "[diff | path]"
disable-model-invocation: true
---

# Security

**Trigger** — A change touches risk, execution, credentials, infrastructure or authentication, or a check is asked for.

**Outcome** — Findings with locations, the two scanners' verdicts, and a statement on each paper-trading layer.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. Follow the `security-review` skill on the diff.
2. `./scripts/check-secrets.sh` must print `nothing found`; `./scripts/check-dependencies.sh` must print `all permitted`.
3. Name the three layers of `.claude/rules/01-security-and-safety.md` (Terraform, the composition roots, the type system) and say for each whether the diff touches it. If it does, run `cargo test -p qip-acceptance --test paper_boundary --test security`.
4. For a consequential change, have the `security-engineer` agent review it. The reviewer never reviews its own implementation.

## On failure

A finding that weakens a paper-trading layer is not ranked against the others. It stops the change.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
