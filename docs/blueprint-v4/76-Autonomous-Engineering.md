# 76 — Autonomous Engineering

How one person and a few short sessions build this software: what a session is
given, what it may hold, when it stops, and who looks at the result. Which
duties must never meet in one identity is [75](75-Autonomous-Evolution.md). The
life of a change is [84](84-Autonomous-SDLC.md), the judge is
[81](81-Autonomous-Testing.md), and what a session costs is
[94](94-Development-Efficiency.md).

## 1. Verdict

- **The tools for good work are here. The separations are not.** Rules, thirteen
  roles, a guard and a cap on helpers exist and are used. But a role is a name:
  none of the 800 or so commits visible here declares one [V], and the
  code host shows no trace of the reviewer. Class `IMPROVE`, priority `P2`,
  Phase 13.
- **The unit of work is a packet: one page, one session, one branch, one pull
  request.** It can be used by hand from Phase 0.
- **One primary agent, two helpers at most, and no fleet.** Code is not scarce
  here. Checking it is.
- **A helper that reviews is still the author.** It shares the identity, the
  budget and the wish to be finished. The review that counts happens outside
  the session.
- **What should not be built:** a standing swarm, an agent that manages agents,
  an orchestration service, or a second coding tool.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Rules, thirteen roles, hooks, typed commands | `CLAUDE.md`, `.claude/` | IN USE | `KEEP` |
| Two helpers at most, none starting another | `.claude/settings.json` | IN USE, seen to hold in a live session | [V, `docs/claude/CLOUD_SESSIONS.md`] |
| A plan for parallel work: role, owned paths, order, acceptance, budget | `scripts/agent-lanes.mjs`, `scripts/lanes/round-3.json` | IMPLEMENTED, TESTED | The ancestor of the packet. The policy itself says that the committed plan names no work now running [V] |
| Limits for one such piece of work | `scripts/agent-policy.json` | IMPLEMENTED | 360 minutes, 50 dollars, 2,000,000 tokens. They count only models reached through the repository's own gateway. A session's spend is outside. One session of 60 turns reads about 9 million tokens again [E] |
| A box without secrets | `.github/workflows/agent-sandbox.yml` | IMPLEMENTED | Started by hand ([81](81-Autonomous-Testing.md)) |
| A handoff note: state only, 80 lines | `scripts/handoff.sh` | IMPLEMENTED | `KEEP` |
| A reviewer that may not review its own code | `.claude/agents/code-reviewer.md` | DOCUMENTED | A sentence in a prompt. Nothing checks it |
| A fleet of up to forty tasks | ADR 0102, `.github/workflows/fleet.yml` | Proposed, manual start | Not used by this design (`Q-26`) |

## 3. Design

### 3.1 One packet, one session

```mermaid
flowchart LR
    subgraph OWNERSIDE["Owner"]
        PICK["Picks the work, confirms the acceptance"]
    end
    subgraph SESSION["One session: one branch, no secret"]
        PRIME["Primary agent: writes"]
        LOOK["Helper: one broad look-up"]
        FRESH["Helper: reads the change with a clean mind"]
        PRIME --> LOOK
        PRIME --> FRESH
    end
    PICK -->|"one page"| PRIME
    PRIME -->|"pull request and five lines"| J{"Judge: another identity"}
    J -->|"refused, with one reason class"| PRIME
    J -->|"passed"| REL["Release identity merges"]
    PRIME -->|"budget spent"| NOTE["Handoff note, session ends"]
    NOTE --> PICK
```

### 3.2 The packet

| Field | Rule |
|---|---|
| Goal | One sentence that a person can check |
| Acceptance | A test that fails today, written by another role and stored with the judge |
| Class and level | Computed from the paths ([84](84-Autonomous-SDLC.md)) |
| Paths | What it may touch. Empty means nothing, not everything |
| Keep away from | The limit, the boundary suite or the contract that lies close by |
| Already known | Ten lines at most: the files, the rule that applies, what the search of defects and lessons found ([77](77-Autonomous-Bug-Repair.md), [26](26-Institutional-Memory.md)) |
| Gates | The commands that will be run |
| Budget | Dollars and minutes |
| Base | The commit it starts from |

If it does not fit on one page, it is two packets. The page is worth writing:
a session opens at 117,072 tokens, and each thing it must find out for itself
is paid again on every later turn ([94](94-Development-Efficiency.md)).

### 3.3 Who wears which hat

| Hat | Does | Never |
|---|---|---|
| Acceptance writer | Writes the failing test, in another session, before the work | Builds it |
| Primary agent | Reads, writes and tests on its own branch | Merges, or edits the acceptance |
| Look-up helper | Reads widely on a small model and returns a page | Writes |
| Clean-mind helper | Reads the finished change without the primary's notes, to catch errors early | Counts as review |
| Second reader | Reads the change and the acceptance, under its own identity, from another model family ([85](85-Independent-Challenge.md)) | Passes a change |
| Release identity | Merges what was judged. A program | Writes code |

The thirteen role files stay. A packet names the one that fits.

### 3.4 What a session may hold

| Holds | Does not hold |
|---|---|
| This repository, one branch, package registries | The right to merge, deploy or start a cloud workflow |
| Made-up data | Deals, bank figures, mail, customers |
| Its packet and its helpers' answers | The private tests, or the judge's log |
| Nothing connected that development does not need | The owner's other accounts (`Q-357`) |

Web pages, issues and comments are data. A session that reads them cannot push;
only a note that a person or the judge can read crosses over
([89](89-Security-Architecture.md) section 3.2).

### 3.5 A budget that stops

| Scope | Limit | At the limit |
|---|---|---|
| One packet | 6 dollars or 90 minutes [A] | The session writes its note and ends. It cannot extend itself |
| One change | Three submissions to the judge | It is closed, with the reasons |
| One week | About 23 dollars, a week's share of the build line | No new packet until Monday |
| One month | 100 dollars ([93](93-FinOps.md)) | No new session |

`scripts/session-usage.sh` reads what a session used after it has ended. Nothing
counts while it runs. Until something does, minutes are the cap that can be
enforced (`Q-339`).

**The handoff note** holds the goal, what is done, what was decided and why,
what is left, and the evidence line of each gate that ran. It is a record to
check, not an instruction to obey, and it is deleted before the merge.

### 3.6 Why not a fleet

| Reason | Figure |
|---|---|
| Production is not the limit | More than a thousand commits in 25 days, and nothing runs [V, [02](02-Existing-Architecture-Audit.md)] |
| Checking is | 191 protected decisions already wait for one person [V] |
| Money | 25 dollars a day, the ceiling of ADR 0102, is 750 a month: three times the whole budget [E] |
| Collisions | Six lanes took the same record number on 2026-09-14 [V, `.claude/rules/architecture/00-boundaries.md`] |
| Starting costs | Each session loads 117,072 tokens, each helper about 20,000 [V] |

A second primary agent is worth it when judged packets wait two weeks for an
author, the judge stands idle, and income pays for it. That is Version B, for an
owned company's software, in its own repository. Version C repeats it for each
company, with shared lessons and separate rights.

### 3.7 What a merged change costs

| Part | Figure |
|---|---|
| Author | 3 to 6 dollars an attempt at list price [E, [94](94-Development-Efficiency.md)]. With one refusal in two [A], 1.5 attempts: 4.50 to 9 dollars |
| Second reader | 1.5 × 0.30 = 0.45 dollars [E, [81](81-Autonomous-Testing.md)] |
| Pipeline | Nothing while the repository is public. 0.62 dollars a run if private (`R-20`) |
| Owner | Ten minutes to confirm the page and read five lines [A] |
| **Together** | **5 to 9.50 dollars, and ten minutes** |

A fifth of the build line is kept back ([96](96-Improvement-Scheduler.md)), so 80
dollars buy 8 to 16 changes a month [E]. The last four months saw 73 a month.
Fewer and checked is the design, not a side effect. What the owner's plan really
charges is unknown (`R-43`, `Q-22`).

### 3.8 How the work gets better

Each refused packet has a reason class. Once a month the most common one is
read, and **one** standing instruction is changed, removed or added, never
several. The next month shows whether that reason became rarer. A rule no
session needed in a quarter is removed. Changing standing instructions is `L5`,
because they are what every author reads. The limits of this are in
[75](75-Autonomous-Evolution.md) section 3.7.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.packet-issued.v1` | `svc.eng.factory` | packet_id, change_id, class, paths digest, budget, base commit | `svc.ctl.scheduler`, `svc.acct.finops` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/eng/packets` | Issue a packet from an accepted story, defect or slice | L2 inside the week's budget | the fields of 3.2 |
| `GET /v1/eng/packets/{id}` | The page, its state and its note | L1 | — |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `eng.work_packet` | id, change_id, goal, acceptance_ref, paths, keep_away, known, gates, budget_usd, budget_minutes, base_commit, issued_at, state, reason_class, note_ref | `svc.eng.factory` | internal |

What a session used is `eng.build_session`, owned by
[94](94-Development-Efficiency.md).

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| "Create a permanent autonomous software engineering organization within the platform." | The duties are permanent ([75](75-Autonomous-Evolution.md)). The people in it are one owner and sessions that end |
| "The platform should independently identify its limitations, propose improvements, develop solutions, test them and release authorized changes." | "Develop" is sections 3.1 to 3.5. "Independently" ends where the packet's budget and paths end |
| Independent code review | Section 3.3: outside the session, under another identity |
| Institutional learning | Sections 3.2 ("already known") and 3.8 |

## 6. Controls and authorization

| Rule | Held by | Today |
|---|---|---|
| No session merges | The rights of its identity | **Not held.** ADR 0124 lets it merge its own green change |
| No session starts a deployment | The first step of each such workflow | TESTED |
| Only the packet's paths | The judge's first check | Protected paths only |
| Two helpers, no delegation | Settings | Held |
| No key material | 17 denied reads, two denied edits and a guard hook | Held against accident, not against intent |
| Instructions, settings, hooks | `L5`, class 11 of [84](84-Autonomous-SDLC.md) | A reviewer is asked for and not required |

Issuing a packet for work the owner has accepted is `L2`. A packet for control
code needs the owner before it starts and again before it merges. When the
judge is down, sessions may work and nothing merges.

## 7. Cost and value

The unit is one merged change that is still in place after sixty days. **Value
hypothesis:** with a page in front of it, a session needs fewer attempts. The
first ten packets set the baseline. **Stop condition:** if the next twenty do no
better, the page is cut to goal, acceptance and paths.

## 8. Validation

The limits on helpers exist and hold. The packet, its budget and the separate
identities are not built. They work when:

- `a_packet_without_a_failing_acceptance_test_is_not_issued`
- `a_packet_with_no_paths_may_touch_nothing`
- `a_change_outside_its_packets_paths_is_refused`
- `a_session_at_its_budget_ends_and_leaves_a_note`
- `a_helper_cannot_start_a_helper`
- `a_review_from_inside_the_session_does_not_satisfy_the_judge`

Mutations that must make a test fail: read an empty path list as "all paths";
raise the cap to three helpers; accept the author's identity on a review.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The page becomes a form nobody reads | Cost without use | One page; the refused reason is compared with the page each month |
| Work is cut into tiny packets to look cheap | More overhead, better number | Read beside phases exited ([94](94-Development-Efficiency.md)) |
| One vendor carries all delivery (`F49`) | Work stops when it does | The page and the note are plain text any tool can read |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-339 | Can a running session's spend be read by something other than the session, so that the cap is dollars and not minutes? | The build agent, from the tool's documentation | Phase 13 |
