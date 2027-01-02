# Delivery plan

The order of the work, and why. Live status is on the [board](https://github.com/users/droderiquesit/projects/1) and in the issues, not here. Nothing starts from this page: the engine stays paused until the owner starts it.

**Size**: 767 tasks in 29 features. 44 are restricted and need the owner's review before merging.

## The longest chain

16 steps. Nothing shortens delivery more than keeping this chain moving.

1. [`ALG-LEDGER-BOOKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/432)
2. [`ALG-LEDGER-BUCKETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/434)
3. [`ALG-LEDGER-STATEMENT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/435)
4. [`ALG-LEDGER-WALLET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/655)
5. [`ALG-LEDGER-SUPPLY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/656)
6. [`ALG-LEDGER-TIMING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/660)
7. [`ALG-TREASURY-AVOID-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1141)
8. [`ALG-TREASURY-FINDER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1142)
9. [`ALG-TREASURY-ASSETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1143)
10. [`ALG-TREASURY-EVERY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1189)
11. [`ALG-TREASURY-SIZE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1174)
12. [`ALG-TREASURY-GIVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1175)
13. [`ALG-TREASURY-CLOCK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1177)
14. [`ALG-TREASURY-LESSONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1182)
15. [`ALG-TREASURY-CAPDAY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1183)
16. [`ALG-TREASURY-WHYPAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1184)

Work that most other tasks wait for: `ALG-AUTH-TYPES-01` (420), `ALG-AUTH-LIMITS-01` (330), `ALG-AUTH-POLICY-01` (250), `ALG-LEDGER-BOOKS-01` (234), `ALG-AUTH-HALT-01` (229), `ALG-LEDGER-BUCKETS-01` (219), `ALG-AUTH-WARRANT-01` (216), `ALG-AUTH-SERVICE-01` (194).

## How Part X joins

The features from `ALG-REGION` to `ALG-TREASURY` were added with Part X of the blueprint. They did not change the first two tasks or the smallest useful result. Some of their tasks could start at once. Most of them extend code that already runs on simulated venues. That does not make them urgent: the repairs in the [audit](AUDIT.md#repairs-in-order) and the chain above come first. `ALG-MOBILE-NATIVE-01` and `ALG-QUANTUM-IMAGE-01` wait for the owner as well.

## The smallest useful result

A person asks whether an action is allowed and gets a reasoned answer, and nothing can happen.

- **Works**: a proposal within every rule gets "yes", with the rules and limits that were applied.
- **Fails safely**: an action with a parameter nobody has set gets "no", naming the parameter. Two proposals of $400,000 that belong together are judged as one.

It needs [`ALG-AUTH-TYPES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/405), [`ALG-AUTH-POLICY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/406), [`ALG-AUTH-LIMITS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/407) and [`ALG-AUTH-SERVICE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/408). It runs beside today's controls and changes none of them.

## The first two tasks

| | First | Companion |
|---|---|---|
| Work | [`ALG-AUTH-TYPES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/405) | [`ALG-MEMORY-HISTORY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/449) |
| Why | 420 tasks wait for it | It repairs a proven fault, `F-EV-08`, and shares no file with the first |
| Package | `specs/001-authority-and-halt`, T001 | `specs/005-institutional-memory`, T001 |
| Proves | AC-003, AC-016, AC-018 | AC-001 to AC-005 |
| Files | `backend/crates/libs/qip-warrant/` (new), `backend/Cargo.toml` and lockfile | `backend/crates/services/qip-world-model/src/features.rs` and its tests |
| Must not change | The three layers that refuse live trading; `qip-compliance` approvals; the signing key classes | Point-in-time reads; the hash-chained log |
| Role | `backend-engineer`; review by `security-engineer` | `data-ai-engineer`; review by `code-reviewer` |
| Skills | `implement-slice`, `test-change`, `security-review` | `implement-slice`, `test-change` |
| Model class | Strongest available, high effort: a mistake here is copied by 420 tasks | Standard, high effort |
| Blocked by | Nothing | Nothing |
| Proof | `cargo test -p qip-warrant`; published canonical-form vectors, every altered field, forged signature, expired and not-yet-valid warrant; no value names a live financial effect | `cargo test -p qip-world-model`; the three questions before and after each correction, the same answer a year later, a question older than the window |
| Must fail when | leave one field out of the digest | keep only the latest version for an instant |
| Merge order | Either first | Either first |
| Undo | Revert the commit; no program uses the crate yet | Revert the commit; no stored data changes its form |

**What the owner says when they want it to start** (a later session, not now):

> Start ALG-AUTH-TYPES-01 and ALG-MEMORY-HISTORY-01 from the delivery plan. Open one pull request for each and do not merge.

## Order of all work

A step can start when every task it needs is merged. Tasks in one step do not need each other. The engine runs two at a time, so a step is a menu and not a schedule.

| Step | Tasks |
|---|---|
| 1 | **AUTH** TYPES; **LEDGER** BOOKS, ENTITIES; **EVIDENCE** REGISTER; **MEMORY** HISTORY; **INQUIRY** CALC, QUESTIONS, TOOLS; **BELIEF** CLAIMS, CAUSE; **LAB** REGISTER, QUANTUM; **INVEST** PAPER; **ALLOC** RECORD, COST; **EVOLVE** RULES, GATES; **ASSURE** CONTROLS; **PLATFORM** WORKFLOW, OUTBOX, LAYOUT; **REGION** BRAINS, AGING, TIME; **TOURNEY** SEAL; **REFLEX** BOOKS, TERMS, SPEED; **QUANTUM** PROBLEM; **EXECUTE** LABEL, LAW; **PLANS** MONEY; **MARKETS** EXPOSE; **SHELL** FRAME, FIGURE; **MOBILE** CORE; **TREASURY** ROADS, CURRENCY, OFFERS |
| 2 | **AUTH** POLICY, LIMITS, HALT, KEPT; **EFFECT** CORE; **LEDGER** STREAM, BUCKETS, KEPT, FOREIGN, PURCHASE; **EVIDENCE** USES, RAW, PACE, PROPOSE, KEPT; **MEMORY** ASOF, RELATIONS, KEPT; **INQUIRY** SHOWN, KEPT, HARD, INFOVALUE, BRAIN, EXAMPLES; **BELIEF** CONFIDENCE, FORECAST, CONFLICT, KEPT, BRAIN, BRAIN; **LAB** ISOLATE, DISCOVER, KEPT, NINE, REPORT, SCREEN, COMBINE, BRAIN, DRILL, EXAMPLES; **INVEST** COUNT, SIZE, BRAIN, BRAIN, BRAIN; **ALLOC** RESCORE, ALLOCATE, WORTH, KEPT, QUERIES, SIGNALS, CEILINGS, DEPARTMENTS, BRAIN, BRAIN; **ACQUIRE** EARNINGS, DEAL; **OPERATE** WALL; **VENTURE** STOP; **EVOLVE** SIMPLER, DEFECTS, TWOWAYS, SLOWER, LENSES, SESSIONS, UNSAFE, RECONSIDER, EXACT; **ASSURE** VAULT, PROBES, SEAL, KEPT, REGISTER, BRAIN, DRILL, DRILL, DRILL; **PLATFORM** DEADLETTER, DOOR, COPIES, KEPT, MATRIX, NAMES, ORGRULES, ADDRESS, OLDWRITE, LOADS, PROFILES, FLOW; **REGION** EXCHANGE, KEPT, BRAIN; **TOURNEY** KEPT, BRAIN, BRAIN; **REFLEX** PACK, STALLS, BRAIN; **QUANTUM** LABEL, REMOVE, KEPT, NOCODES; **EXECUTE** KEYS, SUITE, KEPT, DRILL; **PLANS** EDGES; **MARKETS** RECORDS, CRYPTO; **SHELL** LONGTASKS, CHARTS, ACCESS, SPEEDUI; **MOBILE** PHONE; **TREASURY** LOOKS, PLATFORMS |
| 3 | **AUTH** SERVICE, WARRANT, NEVER, BETS, CONFLICTS, SEVENTEEN, BRAIN; **EFFECT** KEPT; **LEDGER** STATEMENT, DUTIES, KEPT, BRAIN; **EVIDENCE** CHECKS, KEPT, RHYTHM, PAID, ENTRUSTED, LOAD, EXAMPLES; **MEMORY** STUDY, LINEAGE, EXAMPLES; **BELIEF** KEPT, REGRET, DISTRUST, BRAIN; **LAB** MISSING, GRAPH; **INVEST** HONEST, KEPT, FAMILIES, BRAIN; **ALLOC** KEPT, HONEST, RERUN, SAVED, ENGINES, MONEYSTAGE, BRAIN, DRILL, EXAMPLES; **ACQUIRE** STRUCTURE, PARTIES, KEPT, CURSE, DEALFUNNEL, BRAIN; **OPERATE** SERVICES, KEPT, SEPARATE; **VENTURE** DEMAND, ECONOMICS, KEPT; **EVOLVE** HIDDEN; **ASSURE** WATCH, SECOND, TWELVE, SEEDED, SEEDED, PATH; **COMMAND** HOMEDATA, SUSPEND; **PLATFORM** KEPT, ODDFLOW, ROUTINE, ROUTINE, FLOW, FLOW, FLOW, EXAMPLES; **REGION** TOTAL, BRAIN; **TOURNEY** SCORE, KEPT; **REFLEX** DISTILL, NOWAIT, QUOTE, SWITCH; **QUANTUM** IMAGE, JUDGE; **EXECUTE** CHECK, KEPT, AFTERWARDS, SHEETS; **PLANS** VALUE, KEPT, FORMSOF; **MARKETS** EVENTS, HEDGE, LOTS, KEPT, ALIKE, BRAIN, BRAIN, CLASS, CLASS, CLASS, CLASS, CLASS, CLASS, CLASS, CLASS, CLASS, CLASS; **SHELL** SAVE; **MOBILE** EXAMPLES; **LEARN** OUTCOMES; **EXPAND** TRIGGERS; **TREASURY** VENUEBOOK |
| 4 | **AUTH** HALTREAD, APPROVE, ENVELOPE, CHANGE, OBJECTIVES, MODEL, STANDING, BALANCES, ABSENCE, EXAMPLES; **LEDGER** CASH, WALLET, PAYLIST, RECEIVE, LOANS, CONTRACTS; **EVIDENCE** CONVERT, TRUST; **MEMORY** IDENTITY, MEMORY, SEARCH, RESAMPLE; **INVEST** RETIRE, FUNDS, KEPT, CRISES, BRAIN; **ACQUIRE** KEPT, TERMS, BROKERS, FIT; **OPERATE** GROWTH, KEPT; **VENTURE** ROUTES, MARKETING, SALES, MARKET, BRAIN, BRAIN; **ASSURE** RESTORE, TAILS, PLAYBOOKS, ACTORS, SEEDED, SEEDED, SEEDED, DRILL; **COMMAND** HOME, KEPT; **PLATFORM** ACCOUNTS, ROUTINE; **REGION** RETURN, ELEVENREG; **TOURNEY** WEIGHT; **REFLEX** SHED, FAIRVALUE, BRAIN, FORMS, EXAMPLES; **QUANTUM** CALIBRATE, WATCH, DRILL, EXAMPLES; **EXECUTE** ORDERS, KEPT, STAGES, DEDUCT; **PLANS** BRAIN; **MARKETS** PERSONAL, DESIGN, KEPT, RARELOSS, BRAIN, BRAIN, BRAIN, CLASS, CLASS, CLASS; **LEARN** CAUSES, KEPT, REVIEWS; **EXPAND** WAYS, TICKET; **TREASURY** SETTING, FAMILY, SAMEITEM, WATCH |
| 5 | **AUTH** HALTJOIN, CONSOLE, BUDGET, FREEZE, TENSTRESS, HINDSIGHT; **EFFECT** GATE; **LEDGER** CLOSE, SUPPLY, IDLE; **EVIDENCE** STREAMS, DELETE, ADAPTERS, TRAPS, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED, FEED; **MEMORY** WORTH, FORMS; **INVEST** PACING, EXAMPLES; **ACQUIRE** BRAIN; **OPERATE** EXAMPLES; **VENTURE** TRANCHE, RIGHTS, LEAVING; **EVOLVE** PROMOTE; **ASSURE** ORDERED, SEEDED, DRILL; **COMMAND** SEARCH; **PLATFORM** SECRETS, DRIFT, THIRTEEN, SUCCESSOR, ROUTINE; **REGION** REBUILD, FORMS, EXAMPLES; **TOURNEY** SPREAD, RIVALS, BRAIN; **EXECUTE** VIEWS, KEPT, EXITPLAN, EXAMPLES; **PLANS** EXITS; **MARKETS** BETS, KEPT, CRYPTO, CRYPTO, CLASS, CLASS; **MOBILE** OFFLINE; **LEARN** KEPT, PACE, BRAIN; **TREASURY** QUESTIONS, CALLS, GROW, ORDERHALF, LIBBOX, MAKER |
| 6 | **AUTH** STORE; **EFFECT** SERVICE, RECON, REPLAY; **LEDGER** TIMING, AUDIT, ACTIONS, DRILL, DRILL; **EVIDENCE** COMPLETE, REBUILT, DRILL, DRILL, FORMS; **MEMORY** ERASED; **INQUIRY** GATEWAY; **BELIEF** CORRECT; **LAB** SIMULATE; **ALLOC** SUNSET, SHARES, FUNNEL, LOWMONEY; **ACQUIRE** ROOM; **OPERATE** GROUP; **VENTURE** BRAIN, FORMS, EXAMPLES; **EVOLVE** CLASSIFY, CAPS, ITEMS, BUILD, KEPT, SOAK; **ASSURE** JUDGE, KEYLIFE, SEEDED; **COMMAND** BRAKE; **PLATFORM** CLASSES, CRYPTOLIST, TENFOLD, ROUTINE, FLOW; **TOURNEY** WORTH, GROUPRECORD; **EXECUTE** JOURNEY, KEPT, SETTLE; **PLANS** TWO, COURSES; **MARKETS** FIVEEDGES, BRAIN, CRYPTO, CRYPTO, CRYPTO, CLASS, CLASS, FORMS; **SHELL** OBJECTS; **LEARN** LESSONS; **EXPAND** MANDATE; **TREASURY** MOVES, CHAINS |
| 7 | **AUTH** ROLES, FORMS; **EFFECT** MESSAGE, NOTICE, BUY, ABSENCE, EXAMPLES; **LEDGER** BRAIN, FORMS; **INQUIRY** ONEDOOR, RUN, ANSWERS; **BELIEF** DRILL, FORMS; **LAB** CHALLENGE, ECONOMY, DRIVERS, CHURN, QUEUES, COSTMODEL, PATHS, BRAIN; **ALLOC** BOARD; **ACQUIRE** STRESS, BRIEF, CLAIMS; **OPERATE** IMPROVE, KEEP, COVENANTS; **EVOLVE** MODELS, IMPROVER, MEASURES, STATES, UNKNOWNS, KINDS, BRAIN; **ASSURE** ATTEST, SCORES, SEEDED, SEEDED, SEEDED, SEEDED; **COMMAND** ASK, SUMMARY; **PLATFORM** TRACE, ROUTINE, ROUTINE, FLOW; **TOURNEY** FORMS, EXAMPLES; **EXECUTE** DRILL, DRILL, FORMS; **PLANS** COMPARE; **MARKETS** CRYPTO, CRYPTO, CRYPTO; **SHELL** MONEY, APPLIST; **MOBILE** STOP; **LEARN** EXAMPLES; **EXPAND** HOLD, ROUNDS, EARNED, FORBIDDEN; **TREASURY** AVOID, PLACES, VIEWS, MANDATE, POOLS, LOTS, ASK, PICTURE, PLUG |
| 8 | **EFFECT** DEPLOY; **INQUIRY** METHOD, DRILL, DRILL, FORMS; **LAB** OBJECTORS, FORMS; **INVEST** WALL; **ALLOC** EARMARK; **ACQUIRE** DRILL, FORMS, EXAMPLES; **OPERATE** FOURTEEN, CLOSING, BRAIN, BRAIN, DRILL, FORMS; **EVOLVE** TRAIN, DAILYQ, ELEVEN, COMMANDS, BRAIN; **ASSURE** TWOSIGNS, BRAIN, SEEDED, FORMS; **COMMAND** NOTICES, SPLIT; **PLATFORM** SILENCE, BREAKGLASS, TWONAMES, REFUSALS, BRAIN, ROUTINE, ROUTINE; **QUANTUM** METHODS; **PLANS** SURPRISE, FORMS; **MARKETS** CRYPTO, CLASS; **SHELL** SUITES, PANEL, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP; **LEARN** CONTRACTS; **EXPAND** APART; **TREASURY** FINDER, TYPES, FOREIGN, LADDER, WORTH, COINS, RULES, TAXES, INVENTED, ARRIVALS, CONNECT |
| 9 | **EFFECT** FORMS; **INVEST** FORMS; **ALLOC** FORMS; **EVOLVE** RETURN, LABELS, REPEAT, RENT, TOGETHER, PREDICT; **ASSURE** TENRISKS, SEEDED; **COMMAND** LABEL, LADDER, HOURWORTH, BRAIN, DRILL; **PLATFORM** UPKEEP, ONEDOWN, SPLIT, SAMPLES, BURN, ROUTINE, PROMISE, PROMISE, PROMISE, PROMISE, DRILL, DRILL; **QUANTUM** SEVEN, BRAIN, FORMS; **SHELL** PICTURES, VOICE, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, APP, EXAMPLES; **MOBILE** LOST, ROOMS, FIRSTHOUR; **LEARN** FAMILIES, TEAMS; **EXPAND** PAGE; **TREASURY** ASSETS, SIGNS, FORMS, NETWORK, REMAINS, BANKED, SHEETS, OWNPURSE |
| 10 | **EVOLVE** DRIFT, DRILL, FORMS, EXAMPLES; **COMMAND** FORMS; **PLATFORM** FORMS; **SHELL** APP, FORMS; **MOBILE** NOTICES, INVESTOR, DOORS; **LEARN** MONTH; **EXPAND** FORMS; **TREASURY** MORNING, DANGERS, ENGINE, EVERY |
| 11 | **SHELL** APP; **MOBILE** NATIVE; **LEARN** FORMS; **TREASURY** YEAR, BREAKS, SIZE |
| 12 | **MOBILE** FORMS; **TREASURY** PAGE, FLOWDAY, GIVER, RARE |
| 13 | **TREASURY** FLOWPAGE, SPREAD, CLOCK, PURSE, SOLVER, MOVEPROOF |
| 14 | **TREASURY** LESSONS, CHAIN, LEADER |
| 15 | **TREASURY** CAPDAY, PATTERNS, REGRET |
| 16 | **TREASURY** WHYPAGE |

Names are short: **AUTH** TYPES is `ALG-AUTH-TYPES-01`. What each task needs is in its `tasks.md` and in `traceability.yaml`.

## One at a time

These tasks touch the same file without needing each other. The second one starts after the first is merged.

| File | Tasks |
|---|---|
| `backend/crates/apps/qip-api/src/routes.rs` | `ALG-AUTH-HALTJOIN-01`, `ALG-COMMAND-HOMEDATA-01`, `ALG-COMMAND-BRAKE-01`, `ALG-COMMAND-SPLIT-01` |
| `backend/crates/apps/qip-authorityd` | `ALG-AUTH-SERVICE-01`, `ALG-AUTH-HALTREAD-01`, `ALG-AUTH-APPROVE-01`, `ALG-AUTH-BUDGET-01` |
| `backend/crates/services/qip-execution-engine/src/broker.rs` | `ALG-INVEST-PAPER-01`, `ALG-INVEST-WALL-01` |
| `backend/crates/services/qip-learning-engine/src/working_rules_1.rs` | `ALG-TOURNEY-KEPT-01`, `ALG-LEARN-KEPT-01` |
| `backend/crates/services/qip-learning-engine/src/working_rules_2.rs` | `ALG-TOURNEY-KEPT-02`, `ALG-LEARN-KEPT-02` |
| `backend/crates/services/qip-money-engine/src/working_rules_1.rs` | `ALG-LEDGER-KEPT-01`, `ALG-OPERATE-KEPT-01` |
| `backend/crates/services/qip-money-engine/src/working_rules_2.rs` | `ALG-LEDGER-KEPT-02`, `ALG-OPERATE-KEPT-02` |
| `backend/crates/services/qip-world-model/src/working_rules.rs` | `ALG-MEMORY-KEPT-01`, `ALG-LAB-KEPT-01` |

`backend/Cargo.toml` and the lockfile are shared by every task that adds a crate. Such tasks merge one after another, and each updates from `main` first.

Who owns a contract that several features use is listed in [SHARED-DESIGN.md](SHARED-DESIGN.md#who-owns-what-two-features-touch).

## What waits for the owner

| Decision | Holds up |
|---|---|
| [`OD-LIVE`](https://github.com/droderiquesit/quantum-ai-platform/issues/546): Is live financial execution ever wanted? Paper trading is settled by ADR 0003; a yes needs a new decision record first. The blueprint now designs it with five keys and keeps it off. | Nothing at the start. Stays impossible in code. Controls are built for simulated venues only |
| [`OD-PARAMS`](https://github.com/droderiquesit/quantum-ai-platform/issues/547): Which values does the owner set for the 14 families of parameters in blueprint §7.3, such as capital, largest loss and monthly ceiling? That includes one of three risk settings, Careful, Balanced or Bold (§69.7). | Nothing at the start. Actions that need them are denied |
| [`OD-DIRECTION`](https://github.com/droderiquesit/quantum-ai-platform/issues/548): Is the blueprint's wider enterprise the product, with the existing trading platform folded in as `ALG-INVEST` and the features from `ALG-REGION` to `ALG-TREASURY`? | Nothing at the start. Planning follows the blueprint; nothing existing is removed |
| [`OD-CONSTITUTION`](https://github.com/droderiquesit/quantum-ai-platform/issues/549): Ratify the engineering constitution, and which blueprint invariants join it | Nothing at the start. Repository rules bind; invariants are marked as proposals |
| [`OD-ADR`](https://github.com/droderiquesit/quantum-ai-platform/issues/550): Where do new decision records go, now that the register is archived? | Nothing at the start. Decisions are recorded in the plan's research file |
| [`OD-STORE`](https://github.com/droderiquesit/quantum-ai-platform/issues/551): Which database holds the deployed records: a new PostgreSQL client, or the Spanner adapter that already exists? | `ALG-AUTH-STORE-01` |
| [`OD-OUTREACH`](https://github.com/droderiquesit/quantum-ai-platform/issues/552): May approved messages be sent to people outside? ADR 0114 refuses it | Nothing at the start. The product writes drafts only |
| [`OD-AUTOSOURCE`](https://github.com/droderiquesit/quantum-ai-platform/issues/553): May free sources with clear terms start without a person? Today's code does this once a person has approved the category; the blueprint does not allow it | Nothing at the start. Software proposes, a person decides. On 2027-01-01 the owner asked for continuous lawful gathering. That favors a yes, but it does not name categories or a spending cap |
| [`OD-MANDATE`](https://github.com/droderiquesit/quantum-ai-platform/issues/654): What may the platform build, send and spend without asking: which kinds, how much for one idea and in total, how much loss, until when? May it also cover messages to businesses that gave recorded consent, and standard customer terms approved once? Blueprint §36.5 forbids both today. The owner asked for this freedom on 2027-01-01, and the same day set the starting limits: $500 for a first test, $5,000 for one idea, $10,000 in all, a full stop at $3,000 lost, and 90 days counted from the signature. Still open: the kinds of idea and act, the length of a round, the money to wind down, the two questions above, and the signature. These numbers start nothing. | Nothing at the start. Finds, ranks and writes tickets on hold. Nothing is built, sent or spent |
| [`OD-WALLET`](https://github.com/droderiquesit/quantum-ai-platform/issues/657): How much working money may flow by itself, between which of your own places, in which coins, on which chains, and within which limits? One signature on this *flow mandate* (blueprint §68.4) replaces the approval of each transfer. On 2027-01-02 the owner asked for money that moves many times a day through wallets, exchanges and multi-asset banks. Missing: the sum, the places, and the signature. Real money also needs `OD-LIVE` | Nothing at the start. The engine plans on paper and prepares one list. It sends nothing |
| [`OD-EARMARK`](https://github.com/droderiquesit/quantum-ai-platform/issues/704): How is profit divided: the share for tax, the share to bank for good, the reserve, the owner and the common pool? On 2027-01-02 the owner proposed to bank 20% and not invest it again (§69.13). Signed once, the labels in the books are set by themselves. Should the money also move by itself? That would first change blueprint §36.4 and §36.5 | Nothing at the start. The division is calculated and shown. No money moves |
| [`OD-BORROW`](https://github.com/droderiquesit/quantum-ai-platform/issues/1160): May the treasury desk draw by itself on a credit line you have already signed, and up to how much? Finding and comparing loans needs no answer, and signing a loan always stays with a person. On 2027-01-02 the owner asked that the platform can take and follow loans. A yes would first change blueprint §36.5, which forbids new exposure without a person | Nothing at the start. Each draw waits for a person |
| [`OD-ERASE`](https://github.com/droderiquesit/quantum-ai-platform/issues/554): How is content erased from the sealed event record when the law requires it? | Nothing at the start. Plans assume a key for each subject that can be destroyed |
| [`OD-MODELS`](https://github.com/droderiquesit/quantum-ai-platform/issues/555): Which outside model providers may receive which kinds of data, and who is the second provider for challenges? | Nothing at the start. Only public data may leave; a person does the challenging |
| [`OD-QUANTUM`](https://github.com/droderiquesit/quantum-ai-platform/issues/556): May a quantum-style optimizer stay inside the running decision cycle? It runs there today beside a classical one; the blueprint keeps it in the laboratory | Nothing at the start. The switch is built, and today's behavior continues until the owner decides |
| [`OD-ACTIVITIES`](https://github.com/droderiquesit/quantum-ai-platform/issues/641): Which activities, markets, venues and regions come first? Is an investor portal wanted at all? On 2027-01-01 the owner said yes to prediction markets and sports betting, including DraftKings and FanDuel. The owner wants it worldwide, in any state, country and system. On 2027-01-02 the owner asked that taxes stay low: that needs the tax home and an adviser (§69.8). Still needed: the first places to open, and counsel's answer for each | Nothing at the start. Simulated venues and recorded data. Sports and event markets are studied with paper bets; the investor portal stays closed |
| [`OD-QACCESS`](https://github.com/droderiquesit/quantum-ai-platform/issues/642): Should Google be asked for access to its quantum service? It needs a sponsor there | Nothing at the start. Simulation only; no hardware is used |
| [`OD-LANGS`](https://github.com/droderiquesit/quantum-ai-platform/issues/643): May Python be used in the laboratory image? Google's quantum tools need it, and today's rule is Rust everywhere but the browser | `ALG-QUANTUM-IMAGE-01` |
| [`OD-MOBILE`](https://github.com/droderiquesit/quantum-ai-platform/issues/644): Build native apps for Android and iOS, or stay with the installed web page? Native means two more languages and two store accounts | `ALG-MOBILE-NATIVE-01` |

## When something goes wrong

- A task that fails its proof goes back to *In Progress*. Its branch stays; nothing that depends on it starts.
- A merged task that turns out wrong is reverted by its own commit. New controls start beside the old ones, so turning one back is a switch.
- A change of a specification makes its `analysis.md` out of date. The analysis is run again before the next task of that feature starts.
