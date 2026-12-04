# Owner decisions, 2026-12-04

## Decision 30: every PARTIAL row that code can complete is completed before the deployment

The owner wrote, in two messages:

> Complete the 827 partial rows before I deploy.

> Last we spoke there were 827 partial items i need you to complete every
> one you can.

This is the owner's own ruling. It changes the order of work set out in
`docs/blueprint/readiness-2026-11-30.md`, which said a first dev deployment
did not need the open rows closed. The owner now wants them closed first,
wherever that is possible.

### What "every one you can" covers

The register held 827 PARTIAL rows on 2026-12-04. The classification of
2026-11-30 (`docs/blueprint/lanes/wave1130-classification.json`) says what
each waits on:

| Class | PARTIAL rows | Can it be completed by building? |
|---|---:|---|
| BUILD | 378 | Yes. Code or tests are still to be written, and no decision is needed. |
| OWNER | 251 | Not until the owner answers. The 23 grouped questions are in the readiness record. |
| EXTERNAL | 121 | No. Each waits on a vendor, a licence, a credential or an outside party. |
| NOT-CLOSABLE | 77 | No. An existing ruling or ADR refuses the row as written. |

So the build wave takes the 378 BUILD rows. It also takes the 17 MISSING rows
classed BUILD, because they wait on nothing but code either. That is 395 rows.
The plan is `docs/blueprint/lanes/wave1204-plan.json` and the standing brief
for its lanes is `docs/blueprint/lanes/wave1204-README.md`.

The 251 OWNER rows are not built on a guess. Where the readiness record's
recommended answer is the restrictive one and eases nothing, the orchestrator
may take it under the owner's standing delegation and record it here as a
numbered decision, after the build wave's first phase. An answer that would
ease a control, bill anything or name a figure no record states stays with
the owner.

### How a row closes

Unchanged from the earlier waves:

1. A builder completes the row in code, with tests it has mutation-verified,
   and writes down what it built and how it was proven.
2. Two independent readers try to refute the claim, one tracing the code from
   a shipped composition root and one attacking the tests.
3. The register status changes to COMPLETE only when neither reader can
   refute it. A refuted row goes back to its builder once. If it is refuted
   again, it stays PARTIAL with its gap corrected.

A row whose last clause can only be met by a running deployment becomes
DEPLOY-READY under decision 29, not COMPLETE.

### What this does not change

- No live order and no real capital. The three paper-trading layers stay as
  they are.
- No test, guard, refusal or limit is weakened, and no requirement is
  reworded so that it passes.
- No new dependency without an ADR.
- Decision 39 stands. Nothing is deployed or billed until the owner confirms
  the deployment and its monthly cost.
- Agents do not edit protected paths. A row that needs one gets a patch file
  for the owner.

### What the owner should expect

395 rows will not land in one sitting. The pace is set by the account's
usage limits, and in the waves of late November the readers refuted many
first claims, so a row often takes two passes. Progress lands in rounds,
smallest rows first, and each round's result is reported with its counts:
built, upheld, refuted and stopped. No completion date is promised here,
because none has been measured; the first round's counts will give one.
