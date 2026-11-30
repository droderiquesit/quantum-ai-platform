# Owner decisions, 2026-11-30

## Decision 29: a developed row that needs only a deployment is DEPLOY-READY, and every other open row is classified

The owner wrote on 2026-11-30:

> I want you to treat all developed items that are ready to deploy as ready
> to deploy. All other items need to be classified we need to get to point
> where all we need is a deployment to start using the system.

This is the owner's own ruling, not a delegated one. It changes how a row is
graded in one respect. Until now, a row whose code was built and proven
stayed PARTIAL if any clause needed a running deployment, such as an enabled
node, an applied resource, a scrape or a game day. Decision 39 keeps the
deployment paused, so those rows could never close, and the register could
not show how much of the platform waits on nothing but the deployment.

### The new status

The register gains one status, **DEPLOY-READY**. A row is DEPLOY-READY when
all of the following hold:

1. Every clause of its requirement statement and its verification check is
   met by production code in the tree, except clauses that can only be met by
   a running deployment.
2. That code is reached from a composition root the deployment ships (a
   `main.rs` under `backend/crates/apps/`) or from a stage of the kernel
   cycle, under the configuration the deployment will run. Where that
   configuration is not committed yet, the row names the exact change. That is
   either a value in `docs/blueprint/deploy-brief-2026-11-29.md`'s package or
   a protected patch file the owner applies as part of the deployment. A
   change that needs any other owner decision does not qualify.
3. Every test the row rests on asserts its premise and has been
   mutation-verified. A deliberate break fails it for the right reason, and
   the restored code passes.
4. The row records two things:
   - the deployment step it waits on: the component and tranche in the brief;
   - the check to run once deployed: the command, the run, the series or the
     game day that will show the remaining clauses met.
5. Nothing in the row needs a figure, a licence, a vendor, a credential, an
   ADR acceptance or an owner ruling that no record gives.

A DEPLOY-READY row becomes COMPLETE only after the deployment runs and its
recorded check passes. The status is not COMPLETE and is never counted as
COMPLETE.

### The classes for every other open row

Every open row, meaning every row not COMPLETE, gets exactly one class:

| Class | Meaning |
|---|---|
| DEPLOY-READY | As above. |
| BUILD | Code or tests are still to be written in this repository. The work is known, and it needs no owner decision. Builders take these rows to DEPLOY-READY or COMPLETE. |
| OWNER | It waits on an owner decision: an ADR acceptance or amendment, a protected-path patch outside the deployment package, a figure no record states, or a choice that would ease a control. |
| EXTERNAL | It waits on something outside the repository and outside the deployment: a vendor, a licence, a credential, a dataset, an outside party. |
| NOT-CLOSABLE | It is refused or cannot close as written, under an existing ruling or ADR. |

A row gets one class only: the first thing it waits on. A row waiting on both
an owner decision and a deployment is OWNER. Once the owner decides, it is
classified again.

### What this does not change

- No live order and no real capital. The three paper-trading layers stay as
  they are.
- No test, guard, refusal or limit is weakened, and no requirement is
  reworded so that it passes.
- Decision 39 stands. Nothing is deployed until the owner confirms the
  deployment and its monthly cost. DEPLOY-READY names what that deployment
  will switch on, and it dispatches nothing.
- Classification is checked like a grade. Each DEPLOY-READY claim goes to an
  independent skeptic, who tries to show that a clause the row counts as
  waiting on the deployment actually needs code. A refuted claim is BUILD.
