---
name: build
description: Build what the current diff touches and report whether it builds.
argument-hint: "[crate | frontend | release]"
disable-model-invocation: true
---

# Build

**Trigger** — A change that has to compile before anything else is worth running.

**Outcome** — A build of the affected crates or application, or the first error with its location.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. `./scripts/validate.sh --list` shows which crates the diff touches.
2. `cd backend && cargo build -p <crate>` for each one; `cargo build --workspace` if `backend/Cargo.toml` or the lockfile changed.
3. For `frontend/`: `npm run build --workspace portal` in `frontend/`, if `node_modules` is there. If it is not, say so; `./scripts/bootstrap-cloud.sh --frontend` installs it.
4. `make build` (the release profile) only when asked for a release build: it takes minutes and CI runs it on every pull request.

## On failure

Report the first error with `path:line` and the compiler's own message. Do not paste the build log.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
