# Wave 1204: the standing brief for build lanes and reader lanes

Owner decision 30 (`docs/blueprint/owner-decisions-2026-12-04.md`) asks for
every PARTIAL row that code can complete to be completed before the
deployment. This file is the brief. A lane's own prompt names only its lane
key, its branch and the session to report to.

The plan is `wave1204-plan.json` in this directory. Lanes that run together
were formed so that they edit different crates. They still meet in shared
files (`platform.rs`, topic and metric name lists), so keep every change to
what your rows need.

## Build lanes

### Reading your rows

```
python3 -I -c "import json; d=json.load(open('docs/blueprint/lanes/wave1204-plan.json')); print(json.dumps([l for l in d['lanes'] if l['lane']=='AXX'][0], indent=1))"
```

Work the rows in the order listed. For each row read three things:

- its requirement, in `docs/blueprint/requirements/*.json`: the `statement`
  and the `verification.check`. Every clause of both must be met;
- its assessment, in `docs/blueprint/assessment/*.json`: `current`, `gap` and
  `notes`;
- its classification, in `wave1130-classification.json`: `reason` and `work`.
  A classifier wrote these on 2026-11-30 from a read of the tree. It may be
  wrong, and the tree has moved since. The code is the authority.

### What complete means

Two independent readers will try to refute every claim you make. Build to
their standard:

1. **Production code meets every clause.** A library function that nothing
   calls does not meet a clause. The code must be reached from a composition
   root the deployment ships (a `main.rs` under `backend/crates/apps/`) or
   from a stage of the kernel cycle, under committed configuration. Name the
   path from the root to the code.
2. **Tests drive that path and assert their premise first.** Mutation-verify
   every new test: break the implementation, quote the failing line, restore
   the file from a copy, confirm `cmp` reports it identical, and run the test
   green again. A mutation that survives means the test is not finished.
3. **The reader standards the owner has already ruled on apply**:
   decisions 23, 26 and 28 in `docs/blueprint/owner-decisions-2026-11-29.md`
   (when a fault-guard arm counts, when a structural guarantee counts as the
   refusal, and when a truthfully declared pause meets a row).
4. **A clause that only a running deployment can meet** does not make the row
   COMPLETE. Build everything else, record the deployment step it waits on
   and the check to run once deployed, and claim DEPLOY-READY under decision
   29 (`docs/blueprint/owner-decisions-2026-11-30.md`). A row whose check is a
   unit or integration check has no such clause.

### When a row cannot be completed

Say so, precisely: which clause, and what it waits on (an owner decision, an
outside party, a ruling that refuses it). Do not force a row, and do not
reword a requirement. Correct what the classification got wrong. A truthful
STILL-PARTIAL is a good result; a COMPLETE that a reader refutes costs a
second pass.

If a row turns out far larger than its size says, build the slice that
stands on its own, report what remains, and move on.

### What you may decide, and what you may not

Where no record gives a choice or a figure, you may take the restrictive
option when it only adds a refusal, a check or a declaration and relaxes
nothing. List it under `decisions_proposed` with the record it derives from.

Stop the row and report when it would:

- create, enable or ease any live-order path, or weaken a paper-trading layer;
- weaken, skip, `#[ignore]` or delete a test, a guard, a refusal or a limit;
- add a dependency, in `Cargo.toml` or `package.json`;
- need a figure no record states, or a choice that eases a control;
- deploy, apply, dispatch or bill anything.

### Files you do not edit

- **Protected paths**, listed in `scripts/agent-policy.json` under
  `protected_paths`. If a row needs one, write the change as
  `docs/blueprint/lanes/wave1204-<lane>-<row>-protected.patch`, check it with
  `git apply --check`, and say so in your record.
- **The register**: `docs/blueprint/assessment/**`,
  `docs/blueprint/requirements/**`, `docs/blueprint/traceability-matrix.md`
  and `wave1130-classification.json`. Every lane would collide there. The
  orchestrator regrades after the readers.
- **ADR numbers.** Do not create a numbered file under `docs/adr/` or edit
  `docs/adr/README.md`: lanes running in parallel pick the same next number.
  If a row needs a decision record, draft it as
  `docs/blueprint/lanes/wave1204-<lane>-adr-<slug>.md` with
  `Status: Proposed`, and the orchestrator numbers it.

### Your record

Write `docs/blueprint/lanes/wave1204-<lane>.json`:

```
{"lane": "AXX", "branch": "wave1204-AXX", "base": "<sha you branched from>",
 "rows": [{
   "id": "R12-...",
   "claim": "COMPLETE | DEPLOY-READY | STILL-PARTIAL",
   "reason": "one or two sentences",
   "code": ["path: symbol"],
   "caller": "the path from a composition root or cycle stage to the code",
   "tests": ["crate::file::test_name"],
   "mutations": [{"change": "...", "failed": "test and its failing line", "restored": true}],
   "commands": [{"run": "...", "result": "the quoted result line"}],
   "decisions_proposed": [],
   "deploy_step": "", "post_deploy_check": "",
   "remaining": "", "waits_on": ""
 }]}
```

Quote result lines; do not summarise them. A check you did not run is
recorded as not run, with the reason.

### Gates

Run these before your last push, and record each result line:

```
cd backend && cargo fmt --all --check
cd backend && cargo clippy -p <each crate you touched> --all-targets -- -D warnings
cd backend && cargo test -p <each crate you touched> --no-fail-fast
cd backend && cargo test -p qip-acceptance --no-fail-fast
./scripts/check-secrets.sh
./scripts/check-dependencies.sh
```

`qip-acceptance` runs whatever you touched, because it holds the guards that
read the whole tree. Infrastructure rows also run `terraform fmt -check`,
`terraform validate` and the root's `terraform test`; frontend rows run
`npm run lint` and `npm run build`.

Four traps that cost earlier lanes a CI run:

- `order_placement_paths` reads the text `Cell::new(` on any production line
  as an edge cell being built. Build a `std::cell` value with `::default()`.
- CI lists tests with nextest, which calls every test binary with `--list`.
  A `harness = false` test target must print nothing for that argument.
- The meta-linter's secret rule flags a keyword such as "credential" or
  "token", then a colon, then a long token, even in a JSON record. Reword;
  never add an allowlist entry.
- `security.rs` refuses a shipped `conservative_default` site outside its
  reviewed table, and `std::env` outside `backend/crates/apps/**` is
  prohibited (`.claude/rules/domains/core-rust.md`).

### Branch, commits and report

- Work on `wave1204-<lane>` only. One commit per row, pushed as you go.
  Never force-push, never open a pull request, never push anywhere else.
- Commit messages follow `.claude/rules/02-change-management.md`: why, the
  failure prevented, what was verified with its evidence.
- When every row is built or stopped, send the orchestrator session one
  message: the branch's head sha, then one line per row with its claim.
- If a reader's findings come back to you, fix what they found on the same
  branch, update your record, and report again. That is the row's last pass.

## Reader lanes

You did not build what you read, and your job is to refute it. Read the
lane's record at the head sha you were given. For each row claimed COMPLETE
or DEPLOY-READY, run two readers as separate subagents, so that neither sees
the other's reasoning:

- **The callers lens.** Start from a shipped composition root or a kernel
  cycle stage, under committed configuration, and trace to the code. Is every
  clause of the statement and the check met on that path? Is anything reached
  only from tests, or only under configuration nobody has committed?
- **The tests lens.** Does each test assert its premise, drive the production
  path, and fail when the behaviour is broken? Run at least two mutations of
  your own that the builder did not list, aimed at the weakest assertion you
  find. Restore byte for byte, and confirm the tree is unchanged.

Apply decisions 23, 26, 28 and 29 as the builders do. When you are unsure,
the verdict is REFUTED: a row left open costs a pass, and a row closed
wrongly is a false statement in the register.

Fix nothing and push no code. Write
`docs/blueprint/lanes/wave1204-<lane>-readers.json` on the branch you were
given:

```
{"lane": "AXX", "read_at": "<head sha>",
 "rows": [{
   "id": "R12-...",
   "callers": {"verdict": "UPHELD | REFUTED", "evidence": "..."},
   "tests": {"verdict": "UPHELD | REFUTED", "mutations": [{"change": "...", "fired": true}], "evidence": "..."},
   "missing": ["what would have to exist for the claim to hold"]
 }]}
```

Then send the orchestrator session one message: one line per row with both
verdicts.
