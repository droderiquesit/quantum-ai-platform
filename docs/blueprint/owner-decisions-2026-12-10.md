# Owner decisions, 2026-12-10

## Decision 33: every decision but the deployment is delegated, and "ready to release" is the finish line

The owner wrote on 2026-12-10, after the orchestrator reported that the open
OWNER rows wait on 285 distinct decisions:

> Make the best decisions for me. The only decision I need to hold on is to
> deploy. Those waiting for a deploy to close that you keep open I want to
> categorize as ready to release. This way your working until all are ready
> to release. These make every possible decision there is that closes the
> most. I dont want to ever have to make another decision.

### What this decides

1. **The owner keeps one decision: whether and when to deploy.** Every other
   question that the register, a lane or a reader would have put to the owner
   is decided by the orchestrator under this delegation and recorded here,
   numbered 33.1 onward, with the record each choice rests on.
2. **"Ready to release" is decision 29's DEPLOY-READY.** A row is ready to
   release when its code is built and tested, two independent readers have
   upheld that, and the only step left is the deployment and the check
   recorded for after it. The register keeps the `DEPLOY-READY` token, which
   `qip-cli blueprint` and its tests already render; this decision names it
   for the owner, it does not add a status.
3. **Work continues until every row is COMPLETE or ready to release**, or is
   shown, with the reason recorded, to be impossible within the limits below.

### What the delegation does not lift

A delegation of decisions is not a licence to relax what protects capital or
the record. The orchestrator decides within these limits, and a choice that
would cross one is refused, not taken:

- **Paper trading stays absolute.** No decision creates, enables or eases a
  live-order path, a live venue session or a live venue credential, or
  weakens any of the three paper-trading layers. A row that needs one stays
  NOT-CLOSABLE on that basis.
- **No control is eased.** No test, guard, refusal, limit, retention bound or
  security setting is weakened. Where a figure is needed and no record states
  one, the most restrictive defensible value is taken and marked delegated.
- **Money is spent only by the deployment.** A choice that costs money is
  accepted as a design that is off by default, with a stated monthly ceiling,
  and is listed in the deploy brief. The owner's deploy decision is where any
  spending starts.
- **Protected files are still changed only by a person.** A choice that needs
  one is written as a protected patch and folded into the release step, so it
  does not hold a row back from ready to release. Accepting an ADR is recorded
  here; its status line goes in that patch.
- **Nothing is deployed, applied, dispatched or billed** by the orchestrator.

### How the decisions were taken

One agent per batch decided each question against the limits above, citing
the records; an independent reviewer then tried to refute every choice that
touched risk, capital, execution, security, governance, money, a figure or a
protected file, and revised to the restrictive option when unsure. The
choices and the classes they move rows to are recorded as decisions 33.1
onward when that run completes; rows a decision moves toward release still go
through the builder and reader lanes before the register changes.
