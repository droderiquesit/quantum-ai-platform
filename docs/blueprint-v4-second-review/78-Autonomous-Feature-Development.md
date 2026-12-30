# 78 — Autonomous Feature Development

From a need the owner has accepted to something a person uses, and the check
afterwards that it was worth it. Needs are found and ranked in
[74](74-Capability-Expansion.md). The path of each change is
[84](84-Autonomous-SDLC.md), the agents are in
[76](76-Autonomous-Engineering.md), and repair is in
[77](77-Autonomous-Bug-Repair.md).

## 1. Verdict

- **This repository finishes features and does not find out whether anyone
  uses them.** 1,459 of 1,584 register rows are flagged implemented and none
  is in operation ([107](107-Implementation-Roadmap.md)) [V]. The portal has
  75 pages, and no record of which are opened was found [V]. Class `IMPROVE`,
  priority `P2`, Phase 13. The one-page brief costs nothing and starts at
  Phase 1.
- **A feature ends at use, not at merge.** Its prediction is written before the
  work and read after it.
- **Expect about one in three to help** (`R-47`). So the idea is tested by hand
  before it is built, and removal is part of the plan.
- **One feature at a time.** The second place in the week belongs to a repair
  or a control.
- **What should not be built:** a testing platform for a single user, a quota
  of features, or v14.0's proof of progress by "at least 50 changes proposed
  and built by the system". That rewards activity.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Procedures for a feature and for a slice | `.claude/skills/feature/SKILL.md`, `.claude/skills/implement-slice/SKILL.md` | DOCUMENTED, started by hand | Good on code and evidence. They end when the gates pass. Neither asks who will use the result. `KEEP`, extended |
| Stories with acceptance and a level | [108](108-Prioritized-Backlog.md) | DOCUMENTED | Each story names who wants it. None has a prediction |
| Proposals ranked by measured lack | `backend/crates/services/qip-expansion` | TESTED, linked in the deep brain | It ranks research, not software: "Nothing here acts" |
| Switches that start off, each with a cost ceiling | `SwitchBoard` in `backend/crates/services/qip-release-assurance` | TESTED; the command line links it since 2026-12-30 | Four older capabilities. The pattern is right. `KEEP` as the model for the switch in [84](84-Autonomous-SDLC.md) |
| A prediction, a review date, a record of use | — | Absent after a search of `frontend`, `backend` and `scripts` [V] | |

## 3. Design

### 3.1 The path

```mermaid
flowchart TD
    G["Need accepted by the owner (74)"] --> P["One page: who, which number, today's value, the predicted range, the cap"]
    P --> M{"Can the number be read today?"}
    M -->|"no"| F["First slice: measure it"]
    F --> H
    M -->|"yes"| H["Done by hand for one week"]
    H --> Q{"Did it help the person?"}
    Q -->|"no"| X["Closed. The estimate is scored"]
    Q -->|"yes"| A["Acceptance test, by someone who will not build it"]
    A --> S["Slices, thinnest whole path first, switched off"]
    S --> C{"Cap spent before the first usable slice?"}
    C -->|"yes"| X
    C -->|"no"| O["The owner switches it on"]
    O --> R["Day 30: used? Day 60: inside the range?"]
    R -->|"yes"| K["Kept, with its monthly cost"]
    R -->|"no"| T["Changed once, or removed"]
    T --> X
```

The review days are those of [74](74-Capability-Expansion.md) section 3.5.

### 3.2 The page written before the work

Every number below is an example [A].

| Field | Rule | Example: listing alerts turned into deal cards |
|---|---|---|
| Who | A named person or role, and the moment they use it | The owner, Monday, before choosing the week's five |
| Which number | One. Read the same way before and after | Owner's minutes for each listing screened |
| Today | Measured for two weeks. "Not known" makes measuring the first slice | 12 minutes |
| Predicted range | Low and high, by a date | 3 to 6 minutes by day 60 |
| Cap | Dollars and sessions, for all slices together | 40 dollars, about eight sessions |
| Running cost | A month | 4 dollars |
| What it does not do | One line | It contacts nobody |
| How it leaves | What is switched off, what is kept | The switch; the listings stay |

The page is frozen when the first slice starts. A better guess afterwards is a
new page, and the old one is still scored.

### 3.3 The cheapest test first

| Step | Cost | It answers |
|---|---|---|
| Show one finished example, made by hand | An hour | Would the person use it next Monday? |
| Do it by hand for one week | Owner and assistant time | Does it save what was promised? |
| A script, run by hand | One session | Can it be done well enough? |
| The first slice in the program | One to three sessions | Is it still used when it is not new? |

Stop at the first "no". Three kinds of work skip the first two steps: a
control, a legal duty, and a record that must not be lost.

### 3.4 Slices

- Each ends in something a person can open. A layer nobody can see is not a
  slice.
- The first is the thinnest whole path: one source, one card, one page.
- One slice is one work packet and one session
  ([76](76-Autonomous-Engineering.md)). More than five slices means the page
  describes two features.
- A slice stays under 400 changed lines, tests included [A]. That is what one
  person can read on a phone in one sitting. A larger one is cut by what a
  person can open, never by layer.
- Everything lands switched off. A capability may be built before it is used,
  and is switched on by a separate act: the owner's rule of 2026-12-30
  ([decision register](decision-register.md)).
- A fault found on the way is a defect with its own change, not a widening of
  the slice.

### 3.5 Measuring with one user

| Rule | Why |
|---|---|
| Before and after, with the same measure and equal periods | There is no second group to compare with |
| Write down what else changed in the period | A quiet month also saves time |
| Say "after", never "because of" | One user cannot show a cause ([10](10-Counterfactual-Intelligence.md)) |
| Use means the owner's own identity, on at least three days in thirty [A] | An agent opening a page is not use (`Q-336`) |
| An effect smaller than half of today's value is reported as unclear [A] | Small effects drown in ordinary weeks |

Real experiments wait for real numbers of people. To see a rise from 5% to 6%
of visitors who buy takes about 8,300 visitors in each half [E: 16 × 0.055 ×
0.945 ÷ 0.01²]. That is Version B at the earliest.

### 3.6 Removal is a result

| Day | If the answer is no |
|---|---|
| 30, used? | The owner is told. The feature is not improved to rescue it |
| 60, in the range? | One change, inside what is left of the cap, or removal |
| 180, built again today? | Removal is proposed |

Removed means switched off, off the bill and out of the build; its data is
kept or exported first. A control or a record is never removed for being
quiet. Nothing that exists today is removed by this rule: the owner decided on
2026-12-30 that the breadth stays.

### 3.7 Versions

| Version | Feature work |
|---|---|
| A | One feature, one user, one switch |
| B | One feature for each owned company, chosen by its operator, approved under its own rules ([62](62-Portfolio-Company-Operations.md)). Its customers are told what changes |
| C | A feature proven in one company is offered to the others, never imposed |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.slice-accepted.v1` | `svc.eng.factory` | slice_id, feature_id, release_id, spent, left of the cap | `svc.ctl.scheduler`, `svc.acct.finops` |
| `evt.eng.feature-measured.v1` | `svc.eng.factory` | feature_id, day, used_days, predicted, observed, verdict | `svc.know.memory`, `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/eng/features` | Write the page of 3.2 | L2 | who, number, today, range, cap, exit |
| `GET /v1/eng/features` | Pages, state, spend, results | L1 | state |
| `POST /v1/eng/features/{id}/start` | Freeze the page and begin | L4: the owner | cap |
| `POST /v1/eng/features/{id}/result` | Record a reading | L2 | day, observed, what else changed |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `eng.feature` | id, gap_id, who, measure, today, predicted_low, predicted_high, by_date, cap, spent, exit_plan, frozen_at, state | `svc.eng.factory` | internal |
| `eng.feature_slice` | id, feature_id, n, packet_id, change_id, usable, accepted_at | `svc.eng.factory` | internal |

What remains after acceptance is an `eng.capability` row, owned by
[74](74-Capability-Expansion.md).

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| "Automatically discover opportunities for new features." | Found and ranked in [74](74-Capability-Expansion.md); section 3.3 tests them before they are built |
| "Prioritize engineering work based on economic value, technical feasibility, risk reduction and operating cost." | The score in [74](74-Capability-Expansion.md). Feasibility is tested by the script step of 3.3; operating cost is a field of 3.2 |
| "The platform should independently identify its limitations, propose improvements, develop solutions, test them and release authorized changes." | "Develop solutions" is this document. "Authorized" is the start and the switch, both the owner's |
| Commercial capabilities; User experience | The same page, with a customer or the owner as "who" |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Draft a page; try it by hand; build a slice on a branch | L2 |
| Start a feature; release a slice | L4 |
| Switch it on | L4; L5 if it acts outside the platform |
| Raise the cap, move the review day, change the page after it is frozen | L5 |

An agent cannot accept its own feature, count its own visits as use, or choose
the next feature. A feature that needs a limit, a grant or the paper boundary
changed is not a feature. It is a request to the owner.

## 7. Cost and value

| Driver | Figure |
|---|---|
| One feature | About 40 dollars [A, as in [74](74-Capability-Expansion.md)]: eight sessions at about 5 dollars [E, [77](77-Autonomous-Bug-Repair.md)] |
| A month's build line | 100 dollars, of which a fifth is kept for risk and cost work ([96](96-Improvement-Scheduler.md)): two features |
| Useful ones | At one in three: two every three months [E]. The chance that at least one of three helps is 70% [E: 1 − (2/3)³] |

**Value hypothesis:** the owner's hours saved each month by the features that
stay are worth more than the build line, at the owner's own hourly value
(`Q-44`). **Stop condition:** six features in a row outside their range. Then
feature work stops for a month and the pages are read again: the error is in
choosing, not in building.

## 8. Validation

Nothing in section 3 is built. It works when:

- `a_feature_without_a_predicted_range_cannot_start`
- `a_second_feature_is_refused_while_one_is_open`
- `a_feature_is_released_switched_off`
- `a_prediction_cannot_be_edited_after_the_first_slice_starts`
- `a_feature_at_its_cap_starts_no_further_session`
- `a_visit_by_an_agent_does_not_count_as_use`

Mutations that must make a test fail: create the switch in the "on" state; let
the range be edited until day 60; count every identity as use. The measure is
the share of features inside their range, starting from one in three.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The number is chosen because it will move | A success nobody feels | The owner picks it, and may answer "not worth it" on day 60 |
| Owner-hours are not recorded | No feature can be judged | `Q-52`; until then use is counted, not time |
| Removal is never carried out | The bill and the code grow | An unanswered review counts as "remove" for the bill, and switches it off |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-336 | What counts as use when the owner is the only user? The proposal: three different days in thirty | Owner | The first day-30 review |
| Q-337 | May the record of opened views ([95](95-Mobile-Command-Center.md)) start now, on the 75 pages of today's portal, for 60 days, so that the next work goes where the owner is? Only page names, kept inside the platform | Owner | Nothing |
