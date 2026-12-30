# 74 — Capability Expansion

How the platform finds out what it cannot do, chooses which gap is worth
closing, and makes a new capability earn its place. Changing a capability it
already has is in [75](75-Autonomous-Evolution.md); building the change is in
[76](76-Autonomous-Engineering.md) and
[78](78-Autonomous-Feature-Development.md); scientific questions are in
[33](33-Scientific-Discovery.md).

## 1. Verdict

- **Keep the engine and change what it listens to.** The gap engine in the
  tree is disciplined: it bounds its queue, refuses an uncosted item and never
  acts. But its eighteen detectors read a simulated market. None can see the
  gaps that matter now: no verified deal data, no customer, too few
  owner-hours. Class `IMPROVE`, priority `P2`, Phase 13 for the engine; the
  list itself starts in Phase 1 as a table.
- **Its ranking rests on guesses.** The cost of an item is one of four fixed
  numbers, from 1 to 5, and the code says nothing meters the real one [V].
  Rank in dollars and owner-hours from the cost ledger, or do not rank.
- **Assume most ideas fail.** Where ideas were tested properly, about a third
  helped (`R-47`). The score below starts from that number and is corrected
  by the platform's own record.
- **The cheapest answer to a gap is rarely new code.** Ignoring it, using
  something already there, or asking a person come first.
- **A capability nobody used for sixty days is proposed for removal.** v14.0
  has this rule and it is the best line in its section 54.
- **Do not build**: more detectors, a system that starts its own research, or
  a score with more inputs than a person can check.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Seven gap triggers, nine gap classes, an evidence requirement | `backend/crates/services/qip-expansion/src/gap.rs` | TESTED | `KEEP` |
| Eighteen detectors called by the deep brain | `backend/crates/services/qip-expansion/src/detectors.rs` | TESTED, simulated | Declines, drift, residuals, broken reconciliations. All market-side |
| Eleven ranking inputs | `criteria_for` in `desk.rs`, same crate | TESTED | Two of the detectors price their gap; most state an economic value of zero. Cost is a constant per kind of task |
| Research carried out end to end | `executor.rs`, same crate | TESTED for one case | One campaign: the fill bias of a simulated venue. Every other item is recorded as `NotExecutable` with a reason. That honesty is worth keeping |
| Removal of unused modules | Blueprint v14.0 section 54.6 | DOCUMENTED | `KEEP`, as a proposal |
| A gap raised by a cost, a customer, a deal or the owner | — | Absent | Section 3 |

## 3. Design

### 3.1 The loop

```mermaid
flowchart LR
    S["Signals: cost, failures, refusals, owner's notes, lost deals, customers"] --> G["Gap record, with evidence and a number"]
    G --> D["Merged with the same gap seen before"]
    D --> R["Scored in dollars and owner-hours"]
    R --> W["Weekly: the best three, and what is dropped"]
    W --> A{"Cheapest answer that would close it?"}
    A -->|"ignore"| N["Closed with the reason"]
    A -->|"use what exists"| U["A procedure, a prompt or a setting"]
    A -->|"ask"| P["An adviser or the owner"]
    A -->|"adopt"| T["79: the thirteen steps"]
    A -->|"build"| B["78: a slice with a predicted result"]
    U --> M["Measured at thirty and sixty days"]
    T --> M
    B --> M
    M -->|"used, and inside its prediction"| K["Stays, with its monthly cost"]
    M -->|"not"| X["Removed; the estimate is scored"]
    X --> S
```

### 3.2 Where limits show themselves

The brief names thirteen things to improve continuously. Each needs a
measured signal before anything can improve it. "Now" means the measure
exists today.

| To improve | The signal | From | State |
|---|---|---|---|
| Source code | Escaped defects; files that change together too often | Defect record ([77](77-Autonomous-Bug-Repair.md)); version history | Phase 13 |
| Architecture | A fitness function over its budget | [80](80-Architecture-Optimization.md) | Nine measured now |
| Infrastructure | Dollars and minutes per useful result | [93](93-FinOps.md), [91](91-Observability-SRE.md) | Phase 1 |
| Algorithms | Skill against the baseline | [08](08-Metacognition.md) | The scorer exists; nothing calls it |
| Data pipelines | Late, missing or contradictory records | [21](21-Custom-Data-Feeds.md) | Phase 3 |
| AI models | Quality per dollar on fixed cases | [31](31-Model-Routing.md), [82](82-Model-Evolution.md) | Phase 14 |
| Business processes | Owner-hours per finished item | [96](96-Improvement-Scheduler.md) | Phase 1, if the owner records time (`Q-52`) |
| Portfolio company software | The company's own indicators | [62](62-Portfolio-Company-Operations.md) | Phase 18 |
| Testing | Planted faults that were missed | [81](81-Autonomous-Testing.md) | Phase 13 |
| Operational efficiency | Alerts nobody acted on; jobs that produced nothing | [91](91-Observability-SRE.md) | Phase 1 |
| Development processes | Minutes and tokens per merged change | [94](94-Development-Efficiency.md) | Now: 16 to 17 minutes, 117,072 tokens |
| User experience | Requests the owner opened and did not decide | [95](95-Mobile-Command-Center.md) | Phase 15 |
| Commercial capabilities | People reached, replies, payments | [71](71-Revenue-Generation.md) | Phase 8 |

One more signal matters more than all of these and cannot be detected: the
owner writes one line about what wasted their time this week.

### 3.3 The score

The brief asks for four things: economic value, technical feasibility, risk
reduction and operating cost. One formula holds them, in dollars over the
six months before a first review [A]:

`score = p × (V + h × S + L) × 6 − B − 6 × O − h × W`

| Symbol | Meaning | Source |
|---|---|---|
| `V` | Dollars it would earn or save a month | The requester's estimate, scored later |
| `S`, `W` | Owner-hours saved a month; owner-hours to decide and check it | [73](73-Opportunity-Cost.md) |
| `h` | What an owner-hour is worth | The owner (`Q-44`). No answer, no ranking |
| `L` | Expected loss avoided a month: likelihood times impact | The scenario in [97](97-Failure-Scenarios.md) |
| `p` | Chance it works | Starts at one in three for an idea and four in five for a plain check [A, from `R-47`]. Then the record of the last twenty |
| `B`, `O` | Cost to build; cost to run a month | [93](93-FinOps.md) |

Illustrative, with an owner-hour at 40 dollars. Every input is [A]:

| Candidate | V | S | L | p | B | W | O | Score |
|---|---|---|---|---|---|---|---|---|
| Read listing alerts and draft deal cards | 0 | 8 | 0 | 1/3 | 40 | 10 | 4 | 176 |
| A plain alarm when cash nears the reserve floor | 0 | 1 | 30 | 4/5 | 15 | 3 | 1 | 195 |
| A sixth portfolio solver | 0 | 0 | 0 | 1/3 | 60 | 6 | 0 | −300 |

Most of the present repository would score like the third row. That is the
finding, stated as arithmetic.

A gap that touches safety, a legal duty or a record that must not be lost is
not scored. It goes to the front by rule.

### 3.4 Five answers, cheapest first

| Answer | When | Level |
|---|---|---|
| Ignore | The score is negative, or the gap has been seen once | L2, listed for the owner |
| Use what exists | A setting, a prompt, a runbook or a crate no program contains closes it | L3 inside its class |
| Ask a person | The missing thing is judgement, access or permission | The owner's act |
| Adopt | Something outside does it and passes [79](79-Technology-Intelligence.md) | L4 |
| Build | None of the above, and it is close to what earns money | L4 per slice |

### 3.5 Entering and leaving

A capability has an owner who is a person, one number it must move, a
predicted result, a monthly cost and a review date. It enters on trial.

| Day | Question | If the answer is no |
|---|---|---|
| 30 | Has anyone used it? | Tell the owner |
| 60 | Is its number inside the predicted range? | Propose removal |
| 180 | Would it be built again today? | Propose removal |

Removal means out of the build, off the bill and into the archive with its
reason. Controls, records and legal duties are exempt from the idle rule: a
smoke alarm is not useless because it is quiet.

### 3.6 What the finder may not do

It proposes. It cannot start work, raise its own budget, ask for a wider
permission, or edit the score. A gap whose only remedy is more authority is
closed as "needs the owner" ([86](86-Autonomy-Authorization.md)).

### 3.7 Versions

| Version | Expansion |
|---|---|
| A | A table of gaps, the score, the weekly three; two in work at most |
| B | Signals from an owned company and its customers |
| C | One list per company and one shared list; what works in one is offered to the others ([26](26-Institutional-Memory.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.gap-raised.v1` | `svc.eng.factory` | gap_id, target, source, evidence_ref, times_seen | `svc.ctl.scheduler` |
| `evt.eng.gap-decided.v1` | `svc.eng.factory` | gap_id, answer, score, inputs_digest, reason | `svc.know.memory`, `svc.obs.audit` |
| `evt.eng.capability-reviewed.v1` | `svc.eng.factory` | capability_id, day, used, predicted, observed, verdict | `svc.acct.finops`, `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/eng/gaps` | The list with scores and inputs | L1 | target, state |
| `POST /v1/eng/gaps` | Raise a gap; the owner's one line uses this path | L2 | target, text, evidence_ref |
| `POST /v1/eng/gaps/{id}/decision` | Record the answer chosen | L4: the owner confirms | answer, reason |
| `GET /v1/eng/capabilities` | What exists, what it costs, when it was last used | L1 | idle_days |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `eng.gap` | id, target, source, evidence_ref, first_seen, times_seen, score, inputs, answer, decided_at | `svc.eng.factory` | internal |
| `eng.capability` | id, name, person, number, predicted_low, predicted_high, monthly_cost, entered_on, review_on, last_used, state | `svc.eng.factory` | internal |

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| Continuously improve: thirteen targets | Section 3.2, one signal each |
| "The platform should independently identify its limitations" | Sections 3.1 and 3.2. The rest of that sentence is in [75](75-Autonomous-Evolution.md) |
| Automatically discover opportunities for new features. | Section 3.1 raises them; [78](78-Autonomous-Feature-Development.md) builds them |
| Prioritize engineering work based on economic value, technical feasibility, risk reduction and operating cost. | Section 3.3 |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Raise, merge and score a gap | `L2` |
| Close a gap as ignored | `L2`; the weekly page shows it |
| Choose to build or adopt | `L4` |
| Change the formula, the horizon or the starting chance | `L5` |
| Remove a capability | `L4`; a control, `L5` |

## 7. Cost and value

- **Cost**: a table, a formula and one page a week. No model is needed to
  rank. A small model may draft the merge of similar gaps.
- **Value**: work that would not have paid is refused before it is built.
- **Stop condition**: if, after twenty decided gaps, the score ranks no
  better than the owner's first instinct, delete the score and keep the list.

## 8. Validation

- `a_gap_without_evidence_is_refused`
- `ranking_is_refused_while_the_owner_hour_has_no_value`
- `the_finder_cannot_start_work`
- `an_idle_control_is_never_proposed_for_removal`
- `the_starting_chance_is_replaced_by_the_record_after_twenty_results`
- Mutation: remove owner-hours from the formula; the first example must
  change rank and its test must fail.
- Measure: predicted against observed, per decided gap.

The three scores above were computed by hand and checked once by script.
Nothing here has been built.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Estimates are inflated by whoever wants the work | The list ranks enthusiasm (`F88`) | Every estimate is scored; the chance falls with each miss |
| The list grows without end | Nobody reads it | Three a week; a gap seen once and scored below zero closes itself |
| Everything is measured in money | Learning and safety look worthless | Safety and duty go by rule; research has its own capped pool ([72](72-Enterprise-Capital-Allocation.md)) |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-297 | When a capability this process added has gone unused for sixty days, is it switched off, or proposed for removal? The owner declined removals from the present repository on 2026-12-30, so the default is off | Owner | Phase 13 |
