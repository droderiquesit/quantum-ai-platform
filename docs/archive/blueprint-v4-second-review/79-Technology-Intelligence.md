# 79 — Technology Intelligence

How the platform watches the outside technology it uses and might use, and how
one item at a time earns its way in or out. The verdict on each named
technology is in [100](100-Technology-Selection.md); the architecture's own
measures are in [80](80-Architecture-Optimization.md); a gap worth closing is
found in [74](74-Capability-Expansion.md); scientific claims are tested in
[33](33-Scientific-Discovery.md).

## 1. Verdict

- **Watch what is already inside first. The check for that is green and
  wrong.** On the morning of 2026-12-30 the pipeline's scan reported no flaw in
  either web lock file. The public advisory service matched 29 known flaws to the same
  two files: one critical and seven high in development packages, and fourteen
  moderate ones in the web framework that serves the pages [V]. The scan is
  set to skip development packages and everything below high. Pull request
  #370 merged that evening and removed all but one. The setting is still there.
- **A weekly page, not a stream.** The brief lists fourteen things to monitor.
  An owner with one business and no spare hour needs at most five lines a week.
- **Need pulls. Novelty does not push.** An item is examined only if it touches
  something in use or closes a gap already chosen.
- **One trial at a time.** [100](100-Technology-Selection.md) names 17 trials.
  At one a month that is seventeen months of work, so the order matters more
  than the list.
- **Seven days before any new release**, unless it repairs a flaw in something
  in use (`R-53`).
- Class `ADD`. The advisory check is `P1` and takes hours. The radar is `P2`,
  Phase 13. **Do not build**: a crawler of the code host, a model that reads
  every preprint, a popularity score, automatic upgrades, or the automatic
  admission of packages in v14.0 section 54.5.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Rust packages checked for known flaws, licence, duplicates and origin | Jobs `security audit` and `cargo-deny` in `.github/workflows/ci.yml`; `backend/deny.toml` | Operating | `KEEP`. Any advisory fails the check |
| An allow-list with a reason for each package | `scripts/dependency-allowlist.txt`, ADR 0109 | Operating | `KEEP`. 42 packages |
| A scan of every lock file | Job `vulnerability scan`, same workflow | Operating, too narrow | `IMPROVE`. See the first verdict |
| A daily run of any of these | — | Absent | They run when code changes. A flaw published in a quiet week waits |
| Alerts from the code host | A repository setting | Off [V] | The host answers "Dependabot alerts are disabled for this repository" |
| A list of what is inside each build | Job `sbom` | Operating | Rust only |
| 163 verdicts on named technologies | [100](100-Technology-Selection.md) | DOCUMENTED | The first content of the radar |
| A radar, a trial record, a digest | — | Absent | |

## 3. Design

### 3.1 Two loops

```mermaid
flowchart TB
    subgraph used["Every day: what is in use"]
        L["Lock files and pinned images"] --> A["Matched with public advisories"]
        A -->|"no match"| OK["Recorded: checked, clean, at this hour"]
        A -->|"match"| S{"Reachable, or able to run in a build?"}
        S -->|"yes"| F["Repair opened with a deadline (77)"]
        S -->|"no"| E["Accepted in writing, with an end date"]
    end
    subgraph next["Every week: what might be used"]
        W["Releases, papers, prices, notices"] --> N{"Touches something in use, or a chosen gap?"}
        N -->|"no"| D["Dropped; only counted"]
        N -->|"yes"| P["Weekly page: five lines at most"]
        P --> T["One trial: a measure, a budget, an end date"]
        T --> R["In or out, with the reason"]
    end
    F --> M["The radar and the lesson"]
    E --> M
    R --> M
```

### 3.2 What is watched

| The brief's item | Source | How often | It counts when |
|---|---|---|---|
| GitHub | The code host's own interface (`R-51`): releases and notices of projects in use | Weekly | A project in use is archived, changes licence or changes hands |
| Open-source projects | Package indexes | Weekly | It closes a chosen gap |
| AI model releases | The providers' release notes and price pages | Weekly | Price or quality changes on a tier in use ([31](31-Model-Routing.md)) |
| Academic publications | The preprint server's metadata by saved query (`R-51`) | Weekly | It answers an open question in [113](113-Open-Questions.md) |
| Scientific developments | The same, through [33](33-Scientific-Discovery.md) | Monthly | It would change a method in use |
| Quantum research | The same, and the makers' roadmaps | Quarterly | A benefit was replicated at our problem size ([36](36-Quantum-Architecture.md)) |
| Cloud platforms | The provider's notices | Monthly | A price or an end-of-support date touches something in use |
| Database technology | The project's release notes | Quarterly | Support ends, or a measured limit is near |
| GPU advancements | Rental price lists | Quarterly | It changes the arithmetic of [82](82-Model-Evolution.md) |
| Software frameworks | Release notes of frameworks in the lock files | Monthly | A version in use loses support |
| Financial technology | Regulators' and accounting providers' notices | Monthly | A lawful read-only feed becomes available ([15](15-Data-Discovery.md)) |
| Business automation | The owner's line about wasted time ([74](74-Capability-Expansion.md)) | Weekly | A task repeats |
| Dependency advisories | The Rust and code-host advisory databases (`R-50`) | **Daily** | Any match |
| Industry standards | The standards bodies' notices | Quarterly | A standard this platform follows is revised ([90](90-Compliance-Governance.md)) |

### 3.3 Thirteen steps, in a cheaper order

The brief gives thirteen steps. All are kept. Relevance and value are asked
earlier, because they are the cheapest questions and remove the most.

| Order here | The brief's step | It stops here when | Level |
|---|---|---|---|
| 1 | Discover | — | `L1` |
| 2 | Determine relevance | No chosen gap and nothing in use is touched | `L2` |
| 3 | Estimate economic value | The score of [74](74-Capability-Expansion.md), with the cost of leaving added, is not positive | `L2` |
| 4 | Verify legitimacy | The publisher, the source and the package do not match, or the name imitates a known one | `L2` |
| 5 | Validate licensing | The licence forbids the use, or asks for something not given | `L2`; a doubt goes to counsel |
| 6 | Evaluate maturity | One maintainer, no release for a year, or flaws left open | `L2` |
| 7 | Evaluate compatibility | It needs a second runtime, a cluster or a rule broken | `L2` |
| 8 | Build isolated proof of concept | It does not run inside the budget | `L2`, sandbox |
| 9 | Benchmark against existing technology | It does not beat what is there by the margin written first | `L2` |
| 10 | Evaluate migration expenses | Moving in and out costs more than six months of the gain | `L2` |
| 11 | Recommend adoption or rejection | — | `L2` |
| 12 | Execute authorized migration | Not authorized | `L4`; with an ADR |
| 13 | Measure actual results | After sixty days the gain is not there: it leaves | `L3` to measure, `L4` to remove |

### 3.4 The radar

| State | Means | Leaves this state when |
|---|---|---|
| ADOPT | In use, with a person, a cost and a way out | It is replaced or unused for sixty days |
| TRIAL | The one item being tested now | Its end date. There is no extension |
| ASSESS | A gap and a trigger are named, and the trigger has not fired | The trigger fires, or two quarters pass: then `HOLD` |
| HOLD | Not now, with the reason | A new fact arrives. A new opinion is not enough |
| RETIRE | In use and leaving, with a date | It is out of the lock file and off the bill |

Rows marked `TRIAL` in [100](100-Technology-Selection.md) form a queue. Only
the first is on trial.

### 3.5 Rules for code from outside

1. **Wait seven days.** Of ten well-known attacks through packages, eight were
   open for less than a week (`R-53`). A repair for a flaw in use skips the
   wait and gets a second reader.
2. **Exact versions and checksums.** The lock file decides, not a range.
3. **Development packages count.** They run on the machine that holds the
   source and the agent's session. The scan must include them from high
   upwards, and run-time packages from moderate upwards.
4. **An exception has an end date.** "Accepted" without a date is refused.
5. **Popularity is not evidence.** A widely used package was turned against its
   users twice in one year (`R-24`).
6. **One line, one reason, one record.** ADR 0109 stays as it is.

### 3.6 The trial

A container with no credential, no route to the network except the pinned
package, and recorded data. Two days and five dollars at most [A]. The thing
already in use gets the same tuning effort, or the comparison is worthless.
The margin that counts as a win is written before the first run.

### 3.7 Versions

| Version | Technology intelligence |
|---|---|
| A | The daily check, the weekly page, one trial |
| B | The same watch over an owned company's systems and licences |
| C | One radar for each company and a shared one; an adoption in one is evidence for the next |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.res.advisory-matched.v1` | `svc.res.radar` | advisory_id, package, version, scope, severity, repair_version | `svc.eng.healing`, `svc.ctl.command` |
| `evt.res.radar-moved.v1` | `svc.res.radar` | item_id, from_state, to_state, reason, evidence_ref | `svc.know.memory`, `svc.ctl.command` |
| `evt.res.technology-trial-concluded.v1` | `svc.res.radar` | trial_id, item_id, measure, baseline, result, spend, recommendation | `svc.acct.finops`, `svc.know.memory` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/res/radar` | Every item, its state, its reason and its next date | L1 | state, area |
| `GET /v1/res/advisories` | Known flaws in things in use, and accepted exceptions | L1 | severity, scope |
| `POST /v1/res/radar/{id}/trials` | Open the one trial | L2 | measure, baseline, margin, budget, ends_on |
| `POST /v1/res/radar/{id}/state` | Move an item. Into or out of use needs the owner | L4 | to_state, reason, adr_ref |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `res.radar_item` | id, name, area, state, reason, trigger, person, monthly_cost, way_out, next_date | `svc.res.radar` | internal |
| `res.technology_trial` | id, item_id, measure, baseline, margin, budget, ends_on, result, spend | `svc.res.radar` | internal |
| `res.advisory_match` | id, advisory_id, package, version, scope, severity, found_at, closed_at, exception_until | `svc.res.radar` | internal |

## 5. Brief coverage

| The brief's list | Where it is met |
|---|---|
| Continuously monitor: fourteen items | Section 3.2, one row each |
| For each candidate technology: thirteen steps | Section 3.3, one row each |
| Maintain a technology radar: five states | Section 3.4, one row each |

## 6. Controls and authorization

| Situation | What happens |
|---|---|
| Text from a release note, a paper or an issue asks for an action | It is data. The reader has no tool that acts ([85](85-Independent-Challenge.md)) |
| The advisory service cannot be reached | The day is recorded as not checked. Two such days raise an alert |
| A critical flaw in something reachable | The owner is told the same day; the repair opens at once |
| An agent adds a package without a line in the allow-list | The existing check fails |
| A new account, a paid plan or accepted terms are needed | Prepared, and left to the owner (`L5`, [17](17-Account-Management.md)) |

Requests to outside services carry package names and versions and nothing
about the owner or the platform.

## 7. Cost and value

- **Cost**: the sources are free (`R-50`, `R-51`). A small model reading
  200,000 words of notices a week costs under five cents
  [E: about 270,000 tokens at the small tier's input price, `R-25`]. The real
  cost is a quarter of an hour of the owner's week.
- **Value**: the daily check closes a hole found by accident. The radar's value
  is the work it stops.
- **Stop condition**: a quarter in which no line changed a decision makes the
  weekly page monthly. The daily check has no stop condition.

## 8. Validation

- `a_flaw_in_a_development_package_is_reported`
- `a_moderate_flaw_in_a_runtime_package_is_reported`
- `a_release_younger_than_seven_days_is_refused_unless_it_repairs_a_flaw_in_use`
- `an_exception_without_an_end_date_is_refused`
- `a_second_trial_cannot_open_while_one_is_running`
- `an_unreachable_advisory_service_is_recorded_as_not_checked`
- Mutation: restore the scan's present settings. The first two must fail.
- Drill: once a quarter, pin an old version with a known flaw on a branch and
  see the check refuse it.

The count of 29 was made on 2026-12-30 by sending the names and versions in the
two lock files on `main` to the public advisory service, then comparing its
version ranges. After pull request #370 merged, the package manager's own audit
of the two files printed one moderate flaw, in a development package, and none.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| The check reports so much that it is ignored | A real flaw hides in noise | Two thresholds by scope; every exception ends |
| Watching replaces building | A full radar and no customer | Five lines, one trial, a stop condition |
| The waiting period delays a needed repair | A known hole stays open for a week | Repairs for things in use skip it |
| A trusted project is taken over | Hostile code with a good name | Exact versions, the wait, no credentials in builds |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-300 | Will the owner switch on the code host's alerts for this repository? It is one free setting | Owner | Nothing. It narrows today's gap at once |
| Q-301 | Can the Rust and web package tools in use enforce a waiting period themselves, or does the check have to? | The build agent, from the tools' own documentation | Phase 13 |
