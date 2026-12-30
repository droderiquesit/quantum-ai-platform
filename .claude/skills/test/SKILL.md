---
name: test
description: Run the tests the diff touches and quote their result lines.
argument-hint: "[crate | acceptance suite | full]"
disable-model-invocation: true
---

# Test

**Trigger** — A change needs its tests run, or a claim of coverage needs evidence.

**Outcome** — The passed and failed counts for the tests that ran, and a plain list of what did not.

The request, if one was typed after the command: $ARGUMENTS

## Steps

1. No argument: `./scripts/validate.sh`. It runs the changed crates' own tests and the acceptance suites that read the changed paths.
2. A crate: `cd backend && cargo test -p <crate> --no-fail-fast`. A suite: `cargo test -p qip-acceptance --test <suite>`.
3. `full`: `make count`, which counts both columns and exits non-zero on any failure. Use it before a pull request, not after every edit.
4. Quote the `test result:` line or the script's `tests:` line. A failing binary prints `FAILED` and contributes nothing to a sum of the `ok` lines.

## On failure

List the failing tests by name and the first assertion message of each. Do not paste the log.

## Result format

Five short lines, as `CLAUDE.md` asks: STATUS, CHANGES, TESTS, RISKS, NEXT ACTION. Quote the one line that is the evidence for each gate; name every gate that did not run.
