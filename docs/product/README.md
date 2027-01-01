# The product, on one page

Algorik is meant to become an enterprise that researches, decides and learns, with a person in command of everything that costs money or cannot be undone. Today it is a paper-trading research platform. These pages say what is there, what is missing, and in which order to build it.

**Nothing is being built yet.** The engineering engine is paused. Live trading stays impossible.

| Read | To learn |
|---|---|
| [PRD.md](PRD.md) | What the product is for, and what the owner still has to decide |
| [AUDIT.md](AUDIT.md) | What exists, what is missing, what to repair first |
| [DELIVERY-PLAN.md](DELIVERY-PLAN.md) | The order of work, and the first two tasks |
| [NON_FUNCTIONAL_REQUIREMENTS.md](NON_FUNCTIONAL_REQUIREMENTS.md) | Speed, safety, recovery and cost targets |
| [SHARED-DESIGN.md](SHARED-DESIGN.md) | Decisions that all features follow |
| [traceability.yaml](traceability.yaml) | Every link between blueprint, code, finding, requirement and task, for programs |
| [Constitution](../../.specify/memory/constitution.md) | Engineering rules, not ratified yet |

**In numbers**: 17 features, 294 requirements, 500 acceptance criteria, 141 tasks. Product code was read at commit `95a323da`. The target is `docs/blueprint-v4.md`.

**Start here**: [`ALG-AUTH-TYPES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/405), with [`ALG-MEMORY-HISTORY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/449) beside it.

## Features

### Authority and effects

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-AUTH`](../../specs/001-authority-and-halt/spec.md) | A person decides what may happen, and can stop it | 7, 1 | 50 | [18](../../specs/001-authority-and-halt/tasks.md) | [#388](https://github.com/droderiquesit/quantum-ai-platform/issues/388) |
| [`ALG-EFFECT`](../../specs/002-effect-gateway/spec.md) | Exactly what was authorized happens, once, with a receipt | 4, 2 | 22 | [9](../../specs/002-effect-gateway/tasks.md) | [#389](https://github.com/droderiquesit/quantum-ai-platform/issues/389) |
| [`ALG-LEDGER`](../../specs/003-enterprise-ledger/spec.md) | The owner knows what is held, owed and promised | 4, 1 | 30 | [8](../../specs/003-enterprise-ledger/tasks.md) | [#390](https://github.com/droderiquesit/quantum-ai-platform/issues/390) |

### Evidence and knowledge

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-EVIDENCE`](../../specs/004-evidence-acquisition/spec.md) | Outside information arrives lawfully, checked and timed | 8, 0 | 30 | [9](../../specs/004-evidence-acquisition/tasks.md) | [#391](https://github.com/droderiquesit/quantum-ai-platform/issues/391) |
| [`ALG-MEMORY`](../../specs/005-institutional-memory/spec.md) | What was known, and when, can be recalled with its source | 6, 0 | 31 | [8](../../specs/005-institutional-memory/tasks.md) | [#392](https://github.com/droderiquesit/quantum-ai-platform/issues/392) |
| [`ALG-INQUIRY`](../../specs/006-inquiry/spec.md) | Questions worth answering get answered within a budget | 5, 0 | 25 | [7](../../specs/006-inquiry/tasks.md) | [#393](https://github.com/droderiquesit/quantum-ai-platform/issues/393) |
| [`ALG-BELIEF`](../../specs/007-belief-and-calibration/spec.md) | Claims and forecasts are scored and corrected | 3, 0 | 29 | [6](../../specs/007-belief-and-calibration/tasks.md) | [#394](https://github.com/droderiquesit/quantum-ai-platform/issues/394) |
| [`ALG-LAB`](../../specs/008-research-laboratory/spec.md) | Hypotheses survive an honest attempt to kill them | 5, 0 | 23 | [6](../../specs/008-research-laboratory/tasks.md) | [#395](https://github.com/droderiquesit/quantum-ai-platform/issues/395) |

### Investment and companies

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-INVEST`](../../specs/009-investment-research/spec.md) | An edge is proven on paper before anyone believes it | 3, 0 | 27 | [6](../../specs/009-investment-research/tasks.md) | [#396](https://github.com/droderiquesit/quantum-ai-platform/issues/396) |
| [`ALG-ALLOC`](../../specs/010-opportunity-and-allocation/spec.md) | Every use of money and attention is compared with doing nothing | 3, 0 | 26 | [5](../../specs/010-opportunity-and-allocation/tasks.md) | [#397](https://github.com/droderiquesit/quantum-ai-platform/issues/397) |
| [`ALG-ACQUIRE`](../../specs/011-company-acquisition/spec.md) | The owner knows the most a business is worth, and why | 2, 3 | 34 | [7](../../specs/011-company-acquisition/tasks.md) | [#398](https://github.com/droderiquesit/quantum-ai-platform/issues/398) |
| [`ALG-OPERATE`](../../specs/012-company-operations-and-exit/spec.md) | Owned companies improve without being mixed | 0, 2 | 30 | [7](../../specs/012-company-operations-and-exit/tasks.md) | [#399](https://github.com/droderiquesit/quantum-ai-platform/issues/399) |
| [`ALG-VENTURE`](../../specs/013-venture-studio/spec.md) | Products are tested with customers and stopped early | 0, 1 | 21 | [5](../../specs/013-venture-studio/tasks.md) | [#400](https://github.com/droderiquesit/quantum-ai-platform/issues/400) |

### Improvement, assurance and operation

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-EVOLVE`](../../specs/014-capability-evolution/spec.md) | The enterprise improves itself without promoting its own work | 9, 0 | 32 | [10](../../specs/014-capability-evolution/tasks.md) | [#401](https://github.com/droderiquesit/quantum-ai-platform/issues/401) |
| [`ALG-ASSURE`](../../specs/015-independent-assurance/spec.md) | Something separate proves the controls work | 5, 2 | 32 | [9](../../specs/015-independent-assurance/tasks.md) | [#402](https://github.com/droderiquesit/quantum-ai-platform/issues/402) |
| [`ALG-COMMAND`](../../specs/016-command-center/spec.md) | One person sees, asks and steers from a phone | 2, 2 | 23 | [9](../../specs/016-command-center/tasks.md) | [#403](https://github.com/droderiquesit/quantum-ai-platform/issues/403) |
| [`ALG-PLATFORM`](../../specs/017-platform-foundation/spec.md) | Everything runs privately, observably and recoverably | 10, 1 | 35 | [12](../../specs/017-platform-foundation/tasks.md) | [#404](https://github.com/droderiquesit/quantum-ai-platform/issues/404) |

Each feature folder also holds its plan, research, data model, contracts, a quick check, a review checklist and the record of its analysis.

## How complete this is

| Question | Answer |
|---|---|
| Blueprint sections with a decision | 817 of 817: 703 used for requirements, 92 explanation, 17 duplicates, 5 about later profiles |
| Blueprint identifiers with an owner | 926 of 926 |
| Components of the blueprint judged against the code | 91 of 91 |
| First-party crates judged | 79 of 79. Files: 6,231 assigned to a group, none left over |
| Requirements with a criterion and a task | 293 of 293 |
| Components **proven complete** in the code | **0 of 91** |
| Findings with work | 91 of 91 |
| Checklist questions | 204. An independent reader found 97 well answered. The other 107 were then answered; a second reader passed 92 and gave exact corrections for 15, which are applied |

Good documents are not a working product. The only row about the product itself is the one that says 0.

An owner for a blueprint section or identifier means that the feature was written from it. It does not mean that every sentence became a criterion. Of 310 examples, failures and controls that another reader followed one by one, 221 were covered, 65 were not and have been worked in since, 3 are for later, and 21 are only touched in general terms.

## How the work reaches GitHub

Spec Kit 1.5.1 has an optional extension for GitHub issues. It is not installed here. It also does not fit: every feature starts again at `T001`, and it cannot fill the fields of the board. So one script publishes all issues from `tasks.md`, one issue for each task, and finds its own earlier issues by the key hidden at the top of each. A second run changes nothing.

Every issue carries the label `eng:hold`, which the engine leaves alone. Its second hidden line holds its values for the board, so that the board can be filled from the issues at any time.

Live status is on the [board](https://github.com/users/droderiquesit/projects/1).
