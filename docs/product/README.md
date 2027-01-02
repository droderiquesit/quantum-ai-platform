# The product, on one page

Algorik is meant to become a worldwide enterprise that researches, invests, trades, buys and builds businesses, and learns, with a person in command of everything that costs money or cannot be undone. All of it is used through one working environment on a desk or a phone. Today it is a paper-trading research platform. These pages say what is there, what is missing, and in which order to build it.

**Nothing is being built yet.** The engineering engine is paused. Live trading stays impossible in the code. The blueprint now designs it, switched off; using that design is the owner's decision `OD-LIVE`.

| Read | To learn |
|---|---|
| [PLATFORM-BRIEF.md](PLATFORM-BRIEF.md) | The one page every agent reads before its ticket |
| [PRD.md](PRD.md) | What the product is for, and what the owner still has to decide |
| [AUDIT.md](AUDIT.md) | What exists, what is missing, what to repair first |
| [COVERAGE.md](COVERAGE.md) | Where each chapter and list of the blueprint went in the backlog |
| [RECONCILIATION.md](RECONCILIATION.md) | What each earlier blueprint wanted, and where it lives now |
| [VALIDATION.md](VALIDATION.md) | What independent readers found, and whether development can start |
| [DELIVERY-PLAN.md](DELIVERY-PLAN.md) | The order of work, and the first two tasks |
| [NON_FUNCTIONAL_REQUIREMENTS.md](NON_FUNCTIONAL_REQUIREMENTS.md) | Speed, safety, recovery and cost targets |
| [SHARED-DESIGN.md](SHARED-DESIGN.md) | Decisions that all features follow |
| [traceability.yaml](traceability.yaml) | Every link between blueprint, code, finding, requirement and task, for programs |
| [Constitution](../../.specify/memory/constitution.md) | Engineering rules, not ratified yet |

**In numbers**: 29 features, 683 requirements, 2256 acceptance criteria, 767 tasks. Product code was read at commit `95a323da`. The target is `docs/blueprint-v4.md`.

**Start here**: [`ALG-AUTH-TYPES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/405), with [`ALG-MEMORY-HISTORY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/449) beside it.

## Features

### Authority, money and effects

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-AUTH`](../../specs/001-authority-and-halt/spec.md) | A person decides what may happen, and can stop it | 7, 1 | 91 | [31](../../specs/001-authority-and-halt/tasks.md) | [#388](https://github.com/droderiquesit/quantum-ai-platform/issues/388) |
| [`ALG-EFFECT`](../../specs/002-effect-gateway/spec.md) | Exactly what was authorized happens, once, with a receipt | 3, 2 | 29 | [13](../../specs/002-effect-gateway/tasks.md) | [#389](https://github.com/droderiquesit/quantum-ai-platform/issues/389) |
| [`ALG-LEDGER`](../../specs/003-enterprise-ledger/spec.md) | The owner knows what is held, owed and promised | 4, 1 | 91 | [27](../../specs/003-enterprise-ledger/tasks.md) | [#390](https://github.com/droderiquesit/quantum-ai-platform/issues/390) |
| [`ALG-TREASURY`](../../specs/029-global-treasury/spec.md) | One Capital Manager knows each strategy, sends the right amount where it is needed from where it is not, all day, inside a signed mandate, with low cost and tax | 1, 0 | 138 | [70](../../specs/029-global-treasury/tasks.md) | [#1137](https://github.com/droderiquesit/quantum-ai-platform/issues/1137) |

### Evidence and knowledge

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-EVIDENCE`](../../specs/004-evidence-acquisition/spec.md) | Outside information arrives lawfully, checked and timed | 8, 0 | 110 | [42](../../specs/004-evidence-acquisition/tasks.md) | [#391](https://github.com/droderiquesit/quantum-ai-platform/issues/391) |
| [`ALG-MEMORY`](../../specs/005-institutional-memory/spec.md) | What was known, and when, can be recalled with its source | 6, 0 | 47 | [14](../../specs/005-institutional-memory/tasks.md) | [#392](https://github.com/droderiquesit/quantum-ai-platform/issues/392) |
| [`ALG-INQUIRY`](../../specs/006-inquiry/spec.md) | Questions worth answering get answered within a budget | 5, 0 | 53 | [17](../../specs/006-inquiry/tasks.md) | [#393](https://github.com/droderiquesit/quantum-ai-platform/issues/393) |
| [`ALG-BELIEF`](../../specs/007-belief-and-calibration/spec.md) | Claims and forecasts are scored and corrected | 3, 0 | 55 | [15](../../specs/007-belief-and-calibration/tasks.md) | [#394](https://github.com/droderiquesit/quantum-ai-platform/issues/394) |
| [`ALG-LAB`](../../specs/008-research-laboratory/spec.md) | Hypotheses survive an honest attempt to kill them | 5, 0 | 77 | [25](../../specs/008-research-laboratory/tasks.md) | [#395](https://github.com/droderiquesit/quantum-ai-platform/issues/395) |

### Investment and companies

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-INVEST`](../../specs/009-investment-research/spec.md) | An edge is proven on paper before anyone believes it | 3, 0 | 67 | [19](../../specs/009-investment-research/tasks.md) | [#396](https://github.com/droderiquesit/quantum-ai-platform/issues/396) |
| [`ALG-ALLOC`](../../specs/010-opportunity-and-allocation/spec.md) | Every use of money and attention is compared with doing nothing | 3, 0 | 102 | [28](../../specs/010-opportunity-and-allocation/tasks.md) | [#397](https://github.com/droderiquesit/quantum-ai-platform/issues/397) |
| [`ALG-ACQUIRE`](../../specs/011-company-acquisition/spec.md) | The owner knows the most a business is worth, and why | 2, 3 | 82 | [20](../../specs/011-company-acquisition/tasks.md) | [#398](https://github.com/droderiquesit/quantum-ai-platform/issues/398) |
| [`ALG-OPERATE`](../../specs/012-company-operations-and-exit/spec.md) | Owned companies improve without being mixed | 0, 2 | 61 | [17](../../specs/012-company-operations-and-exit/tasks.md) | [#399](https://github.com/droderiquesit/quantum-ai-platform/issues/399) |
| [`ALG-VENTURE`](../../specs/013-venture-studio/spec.md) | Products are tested with customers and stopped early | 0, 1 | 59 | [16](../../specs/013-venture-studio/tasks.md) | [#400](https://github.com/droderiquesit/quantum-ai-platform/issues/400) |

### Regions, markets and execution

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-REGION`](../../specs/018-regional-intelligence/spec.md) | Regions think and act on their own, inside limits that age | 5, 0 | 45 | [13](../../specs/018-regional-intelligence/tasks.md) | [#562](https://github.com/droderiquesit/quantum-ai-platform/issues/562) |
| [`ALG-REFLEX`](../../specs/020-fast-paths/spec.md) | Fast decisions are compiled, bounded and never wait | 4, 0 | 41 | [15](../../specs/020-fast-paths/tasks.md) | [#564](https://github.com/droderiquesit/quantum-ai-platform/issues/564) |
| [`ALG-EXECUTE`](../../specs/022-execution-control/spec.md) | Every control for real execution is proven on simulated venues | 6, 1 | 63 | [24](../../specs/022-execution-control/tasks.md) | [#566](https://github.com/droderiquesit/quantum-ai-platform/issues/566) |
| [`ALG-PLANS`](../../specs/023-multi-leg-opportunities/spec.md) | Plans of 2 to 20 legs are valued with every way they can fail | 3, 0 | 38 | [12](../../specs/023-multi-leg-opportunities/tasks.md) | [#567](https://github.com/droderiquesit/quantum-ai-platform/issues/567) |
| [`ALG-MARKETS`](../../specs/024-markets-and-hedging/spec.md) | All markets, hedges and goods use one set of records | 2, 0 | 120 | [49](../../specs/024-markets-and-hedging/tasks.md) | [#568](https://github.com/droderiquesit/quantum-ai-platform/issues/568) |

### Rival models, quantum and learning

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-TOURNEY`](../../specs/019-competing-models/spec.md) | Rival models answer blind, and the mix must beat the best of them | 1, 0 | 45 | [14](../../specs/019-competing-models/tasks.md) | [#563](https://github.com/droderiquesit/quantum-ai-platform/issues/563) |
| [`ALG-QUANTUM`](../../specs/021-hybrid-quantum-ai/spec.md) | Quantum and classical methods compete on the same problem, honestly labelled | 1, 0 | 41 | [15](../../specs/021-hybrid-quantum-ai/tasks.md) | [#565](https://github.com/droderiquesit/quantum-ai-platform/issues/565) |
| [`ALG-LEARN`](../../specs/027-outcome-learning/spec.md) | Results change the future only when they survive a test for luck | 1, 0 | 44 | [14](../../specs/027-outcome-learning/tasks.md) | [#571](https://github.com/droderiquesit/quantum-ai-platform/issues/571) |
| [`ALG-EXPAND`](../../specs/028-expansion-engine/spec.md) | Chances nobody listed are found, ticketed, and grown inside a signed mandate | 1, 0 | 40 | [11](../../specs/028-expansion-engine/tasks.md) | [#645](https://github.com/droderiquesit/quantum-ai-platform/issues/645) |

### The working environment

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-SHELL`](../../specs/025-financial-operating-system/spec.md) | One working environment shows and steers the whole enterprise | 2, 2 | 236 | [75](../../specs/025-financial-operating-system/tasks.md) | [#569](https://github.com/droderiquesit/quantum-ai-platform/issues/569) |
| [`ALG-MOBILE`](../../specs/026-mobile-and-portals/spec.md) | The phone is a full instrument, and outsiders have their own rooms | 2, 0 | 32 | [13](../../specs/026-mobile-and-portals/tasks.md) | [#570](https://github.com/droderiquesit/quantum-ai-platform/issues/570) |

### Improvement, assurance and operation

| Feature | Outcome | Components: part, missing | Criteria | Tasks | Issue |
|---|---|---|---|---|---|
| [`ALG-EVOLVE`](../../specs/014-capability-evolution/spec.md) | The enterprise improves itself without promoting its own work | 9, 0 | 133 | [41](../../specs/014-capability-evolution/tasks.md) | [#401](https://github.com/droderiquesit/quantum-ai-platform/issues/401) |
| [`ALG-ASSURE`](../../specs/015-independent-assurance/spec.md) | Something separate proves the controls work | 5, 2 | 114 | [42](../../specs/015-independent-assurance/tasks.md) | [#402](https://github.com/droderiquesit/quantum-ai-platform/issues/402) |
| [`ALG-COMMAND`](../../specs/016-command-center/spec.md) | One person sees, asks and steers from a phone | 2, 2 | 44 | [16](../../specs/016-command-center/tasks.md) | [#403](https://github.com/droderiquesit/quantum-ai-platform/issues/403) |
| [`ALG-PLATFORM`](../../specs/017-platform-foundation/spec.md) | Everything runs privately, observably and recoverably | 10, 1 | 158 | [59](../../specs/017-platform-foundation/tasks.md) | [#404](https://github.com/droderiquesit/quantum-ai-platform/issues/404) |

Each feature folder also holds its plan, research, data model, contracts, a quick check, a review checklist and the record of its analysis.

## How complete this is

| Question | Answer |
|---|---|
| Blueprint sections with a decision | 1,016 of 1,016: 891 used for requirements, 101 explanation, 19 duplicates, 5 about later profiles |
| Blueprint identifiers with an owner | 1,198 of 1,198 |
| Components of the blueprint judged against the code | 122 of 122 |
| First-party crates judged | 79 of 79. Files: 6,231 assigned to a group, none left over |
| Requirements with a criterion and a task | 683 of 683 |
| Components **proven complete** in the code | **0 of 122** |
| Findings with work | 122 of 122 |
| Checklist questions, first 17 features | 204. An independent reader found 97 well answered. The other 107 were then answered; a second reader passed 92 and gave exact corrections for 15, which are applied |

Good documents are not a working product. The only row about the product itself is the one that says 0.

An owner for a blueprint section or identifier means that the feature was written from it. It does not mean that every sentence became a criterion. Of 310 examples, failures and controls that another reader followed one by one, 221 were covered, 65 were not and have been worked in since, 3 are for later, and 21 are only touched in general terms.

## How the work reaches GitHub

Spec Kit 1.5.1 has an optional extension for GitHub issues. It is not installed here. It also does not fit: every feature starts again at `T001`, and it cannot fill the fields of the board. So one script publishes all issues from `tasks.md`, one issue for each task, and finds its own earlier issues by the key hidden at the top of each. A second run changes nothing.

Every issue carries the label `eng:hold`, which the engine leaves alone. Its second hidden line holds its values for the board, so that the board can be filled from the issues at any time.

Live status is on the [board](https://github.com/users/droderiquesit/projects/1).
