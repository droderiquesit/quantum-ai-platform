# 01 — Platform Mission

What the platform is for, in an order that can decide between two pieces of
work. The capabilities the mission implies are mapped in
[06](06-Business-Capabilities.md); where money goes is in
[72](72-Enterprise-Capital-Allocation.md).

## 1. Verdict

- **The brief's mission is a list, and a list cannot choose.** It names
  twenty-eight things to do continuously and twenty-three organizations to
  be. One owner with no income cannot be twenty-three organizations. This
  document keeps every item and puts them in an order.
- **The order is: stay lawful and solvent, keep true records, earn, then
  acquire, then operate, then allocate, then scale.** Each step is entered on
  evidence from the one before it, not on a date.
- **The owner has settled the scope, and one text still disagrees with it.**
  On 2026-12-30 the owner kept the whole breadth: eight engines, none of
  them the purpose of the others, and acquisition as one of them (ADR 0769,
  v14.0 section 73). `CLAUDE.md` and the vision document still say the users
  are a research and risk desk and that outside customers are a non-goal.
  Amending those two texts is what is left of `OD-01`.
- **"Minimal human intervention" is accepted for work that can be repaired
  and refused for work that cannot.** The measure is owner-minutes per week,
  not the absence of the owner.
- **Doing nothing is a decision the platform must be able to recommend, and
  it is the baseline every other use of money is compared with.**

## 2. What exists today

| Statement of purpose | Where | What it says |
|---|---|---|
| The working agreement | `CLAUDE.md` | A paper-trading research platform for the research and risk desk. Non-goals: live orders, retail distribution, a trading venue, a general machine-learning platform |
| The vision | `docs/product/VISION.md` | The same non-goals, plus "benchmark outperformance as a software goal" |
| Blueprint v14.0, section 44 | `docs/blueprint/source/algorik-master-blueprint-v14.0.md` | "A business that runs itself", judged by one number: the growth rate of money the owner could withdraw. It "amends no decision record and no rules file" |
| Blueprint v14.0, section 63 | The same file | Honest odds and five conditions that stop the work |
| Blueprint v14.0, section 73, added on 2026-12-30 | The same file | "A global, autonomous, self-learning, self-expanding and self-improving quantum AI investment and economic intelligence platform", in eight engines, built before it is switched on |
| The brief, section 1 | `source/review-brief-2026-12-30.txt` | The long-term mission this document answers |

All five are DOCUMENTED. None is verified by an outcome: there has been no
income to judge any of them. The last one governs.

## 3. Design

### 3.1 The mission, restated so that it can decide

> Grow the owner's wealth over the long run, lawfully and after every cost,
> by knowing what is true earlier and more exactly than others, and by
> putting money only where the evidence says it earns more than doing
> nothing. Never risk what cannot be lost, never act where an act cannot be
> undone without the owner, and never keep a record that cannot be checked.

This keeps v14.0's one number: the growth rate of the logarithm of wealth the
owner could withdraw, with the Treasury bill rate as the hurdle (`R-33`). It
adds what v14.0 leaves to its locks: the order of obligations. An order is
not a scope. Every engine stays; this says which one may be switched on
before which.

### 3.2 The order of obligations

```mermaid
flowchart TB
    C1["1. Stay lawful, solvent and stoppable"] --> C2["2. Keep true records"]
    C2 --> C3["3. Earn the first income"]
    C3 --> C4["4. Research acquisitions"]
    C4 --> C5["5. Own and improve one business"]
    C5 --> C6["6. Allocate across pools"]
    C6 --> C7["7. Scale what has earned"]
    C3 -.->|"no income after the stop conditions"| STOP["Owner decides: continue, shrink or close"]
    C4 -.->|"no deal clears the hurdle"| HOLD["Preserve capital and take no action"]
    C5 -.->|"the business underperforms plan"| FIX["Repair before any second purchase"]
```

| Step | Entered when | The platform's job | Left when |
|---|---|---|---|
| 1 | Always in force | Hold the locks; refuse what is unlawful or irreversible without the owner | Never |
| 2 | Always in force | Books, evidence classes, a log that replays | Never |
| 3 | The lean runtime has run for thirty days, and the owner has opened one route (`OD-21`) | Find someone who pays, by the cheapest test | Income covers running cost three months running |
| 4 | `OD-04` and `OD-05` are answered | Find, screen, value and test the financing of candidates. Research only | A candidate clears every screen and the owner chooses to pursue it |
| 5 | A purchase has closed, by the owner's acts | Report, plan, monitor and improve one company | Twelve months of results at or above the plan |
| 6 | More than one pool holds real money | Compare every use of capital with every other and with cash | Never |
| 7 | Step 5 has succeeded once | Repeat what worked; stop what did not | — |

Steps 3 and 4 may run together: research costs little, and v14.0 already
argues that income comes before investing. Step 5 never starts before the
owner decides `OD-02`.

### 3.3 What "continuously" and "24/7" mean here

The brief's long-term objective is a continuously operating 24/7 intelligent
enterprise platform functioning with minimal human intervention within
authorized boundaries. The review accepts it with three definitions:

- **Continuously operating** means scheduled and event-driven work that runs
  without being asked. In Version A that is a handful of jobs, not a fleet.
- **Minimal human intervention** is measured: owner-minutes per week on
  routine work, with a target of thirty (v14.0 section 46.1), plus the time
  to read and decide each protected action. A design that lowers the first
  number by hiding the second has failed.
- **Authorized boundaries** are the five levels and the protected list in
  [86](86-Autonomy-Authorization.md). They do not widen with capability.

## 4. Contracts

This document owns no events, paths or tables.

## 5. Brief coverage

### 5.1 The mission sentence

The brief: to continuously increase intelligence, acquire knowledge, discover
economic opportunities, generate sustainable revenue, build wealth, acquire
productive assets, improve businesses, manage capital and evolve its own
capabilities. Every clause is kept; section 3.2 gives the order. The primary
objective, to maximize sustainable, lawful, risk-adjusted economic value, is
the one number of section 3.1 under the constraints of section 6.

### 5.2 The twenty-eight activities

Each verb is mapped to the stage of the existing eight-stage cycle it belongs
to, the highest autonomy level at which the platform may do it alone, and
the service that owns it. A level of `L5` means the platform prepares and the
owner acts.

| Activity | Meaning here | Cycle stage | Alone up to | Owning service |
|---|---|---|---|---|
| OBSERVE | Read sources under a licence record | SENSE | L1 | `svc.data.ingest` |
| DISCOVER | Find candidate sources, opportunities, businesses | DISCOVER | L1 | `svc.data.catalog`, `svc.acq.sourcing` |
| RESEARCH | Form and test a written hypothesis | UNDERSTAND | L2 | `svc.res.lab` |
| ACQUIRE | Obtain data or knowledge lawfully; a purchase is the owner's | SENSE | L2, L5 to pay | `svc.data.procure` |
| VALIDATE | Check a fact, a document or a result against an independent source | UNDERSTAND | L2 | `svc.data.quality` |
| LEARN | Change behaviour from a scored outcome | LEARN | L3 | `svc.ai.evals` |
| REMEMBER | Keep what was learned with its evidence and its date | LEARN | L2 | `svc.know.memory` |
| REASON | Draw a conclusion that states its evidence | REASON | L2 | `svc.ai.agents` |
| UNDERSTAND | Model how something works, with what would refute the model | UNDERSTAND | L2 | `svc.know.graph` |
| PREDICT | State a forecast with an interval before the outcome is known | REASON | L2 | `svc.ai.evals` |
| SIMULATE | Try a decision on a model of the world | SIMULATE | L2 | `svc.sim.twin` |
| EXPERIMENT | Run a bounded test with a budget and a stop | SIMULATE | L3 | `svc.res.lab` |
| INVENT | Propose a method or product that did not exist here | DISCOVER | L2 | `svc.res.lab` |
| CREATE | Draft a document, model, product or company plan | DECIDE | L2 | `svc.ops.ventures` |
| DEVELOP | Write software through the judge | ACT, internal | L3 for approved classes | `svc.eng.factory` |
| TEST | Prove a change against tests the author cannot edit | ACT, internal | L3 | `svc.eng.quality` |
| INVEST | Size and place capital: simulated alone, real by the owner | ACT | L4 simulated, L5 real | `svc.fin.portfolio` |
| FINANCE | Model and compare structures; an application is the owner's | DECIDE | L2, L5 to apply | `svc.acq.financing` |
| ACQUIRE BUSINESSES | Find, value and diligence; contact, offers and signatures are the owner's | DECIDE | L2, L5 to act | `svc.acq.pipeline` |
| OPERATE | Report on and monitor an owned company | SENSE to LEARN | L3 inside the company's delegated access | `svc.ops.company` |
| TRANSFORM | Plan and track improvement initiatives | DECIDE | L2, L5 for changes to people or contracts | `svc.ops.transformation` |
| SCALE | Repeat what has earned, within the pools' limits | DECIDE | L2, L5 to commit | `svc.ops.holdco` |
| OPTIMIZE | Improve a measured quantity without loosening a limit | LEARN | L3 | `svc.acct.finops`, `svc.fin.portfolio` |
| REPAIR | Fix a fault from a pre-approved class | ACT, internal | L3 | `svc.eng.healing` |
| ADAPT | Change configuration or routing in response to a measurement | LEARN | L3 | `svc.ai.gateway` |
| MODERNIZE | Replace a technology after a recorded trial | DECIDE | L2, an ADR to adopt | `svc.res.radar` |
| EXPAND | Add a capability with its failure scenarios and stop condition | DECIDE | L2, the owner for a new plane | `svc.res.radar` |
| EVOLVE | Change its own code or prompts through the judge; never its own authority | ACT, internal | L3 for approved classes | `svc.eng.factory` |

### 5.3 What the platform must weigh

The fourteen destinations for capital and resources that the brief lists are
assessed in [06](06-Business-Capabilities.md) and allocated in
[72](72-Enterprise-Capital-Allocation.md). The sentence that governs them is
the brief's own: the platform must understand that sometimes the optimal
decision is to preserve capital and take no action. Here that is a rule, not
a sentiment: every proposal is compared with cash at the bill rate, and "no
action" is recorded as a decision with its reasons
([73](73-Opportunity-Cost.md)).

## 6. Controls and authorization

The brief states that capital preservation, legal compliance, security,
financial integrity and independent authorization are mandatory constraints.
Each has a structural holder, and none is weighed against return.

| Constraint | Held by | Fails how |
|---|---|---|
| Capital preservation | Loss floors per pool; the enterprise risk plane, which alone can only tighten ([42](42-Financial-Risk.md)) | New risk stops everywhere |
| Legal compliance | Licence records before use; counsel before any securities, lending or employment act ([90](90-Compliance-Governance.md)) | The act is not drafted for sending |
| Security | Zones that hold no credential; secrets as files; a guard on everything read ([89](89-Security-Architecture.md)) | The reader path is cut |
| Financial integrity | An append-only, hash-chained ledger; real and simulated money as different types ([44](44-Financial-Accounting.md)) | Everything that books stops |
| Independent authorization | Author, challenger and authorizer are three principals; protected acts need the owner ([86](86-Autonomy-Authorization.md)) | The request expires unapproved |

## 7. Cost and value

A mission costs nothing to write and a great deal to get wrong: the last
three weeks produced 1,084 commits toward a purpose the rules files, the
blueprint and the brief each describe differently. The value of this document
is one page the owner can hold a proposal against. Its stop condition: if a
quarter passes and no act of the platform was refused or reordered because
of this page, it is decoration and should be deleted.

## 8. Validation

- The amended mission and non-goals are an ADR, written in the house form
  and accepted by the owner. Until then `CLAUDE.md` governs as written.
- The order of obligations is checked each quarter: the review in
  [96](96-Improvement-Scheduler.md) records which step the platform is on and
  the evidence that entered it.
- Owner-minutes per week are logged from the first day of Version A.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The mission is accepted in full and the order is ignored | Twenty-three organizations are started at once | The roadmap's entry criteria are the order |
| "Minimal intervention" becomes a goal in itself | Approvals are batched until nobody reads them | Each protected action is a separate decision ([86](86-Autonomy-Authorization.md)) |
| The one number rewards risk | Larger bets look like progress | The logarithm, the loss floors and the hurdle are part of the number |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-11 | What wording of the non-goals in `CLAUDE.md` and the vision document matches the owner's decision of 2026-12-30? Section 3.1 is the proposal | Owner (`OD-01`) | Phase 0 |
| Q-12 | Is the one number measured for the owner alone, or for a legal entity that may later have other investors? | Owner, with counsel (`OD-14`) | Phase 7 |
