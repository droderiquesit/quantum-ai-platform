# Independent check of the design

Done on 2027-01-01, on documents only. It answers two questions: is the design complete and consistent, and can continuous development start?

**In short.** Three readers who had not written the documents found 76 points, 32 of them material. Later readings of chapters 64, 67 and 68 found 15, 15 and 12 more, and chapters 69 and 70 ten more each. All were corrected. The design covers every area of the directive. **It is not proof that anything works**: none of the 122 components is complete in the code, no speed or return has been measured, and the readers were AI agents of one family and not outside experts.

## What was done

| Round | Reader | Looked at | Points, material |
|---|---|---|---|
| 1 | Architecture role | Vision, economics, finance, intelligence, AI, quantum, learning, markets, companies, science | 27, 12 |
| 1 | Security role | History, technology, interface, phone, network, security, reliability, cost, requirements, backlog | 30, 15 |
| 2 | Review role, fresh | Whether the corrections of round 1 are right; five named items in each of seven parts of the directive | 19, 5 |

The corrections of round 2 were checked by the author and by the structure script. The five material ones were read again by the round 2 reader: all five are resolved, and three small wording gaps that came up were closed.

**Chapter 64, the expansion engine**, was written later the same day and read by a fresh reader in the review role. The 15 points were corrected by the author and not read again by another person or agent. The most important ones:

| Finding | Correction |
|---|---|
| A mandate could have covered acts that §36.5 keeps with the owner | It is an envelope and can cover nothing an envelope cannot |
| Several mandates, silent renewal or one idea split in parts would have multiplied the caps | One total cap, one loss limit, no renewal, related items counted as one (`specs/028`, AC-029, AC-030) |
| The chapter on worldwide money offered a bridge for coins, let software raise a target and freed money at two different moments | A later reader found 15 points on 2 January 2027; all were corrected in chapter 67 and `specs/029` before its tasks were published |
| Money that flows by itself could have left an exchange past the wallet's guard, and protection could have been blocked by its own limits | A security reading found 12 points on 2 January 2027. Payout keys now need limits at the venue, and moves that bring money home always keep the right of way (chapter 68) |
| The loop applied its own budget step and chose its own target | `AU-01` releases the step; `AS-02` checks the number first and the result later |
| "Loss" was not defined, and the example seemed to exceed it | Defined in §64.7; the example reaches $2,040 of $3,000 |
| Any web page could have raised a severity-1 alarm | Only an attempt by one of our own identities does |
| The promised freedom is smaller than it sounds: messages and customer terms still need the owner | Said openly, and part of `OD-MANDATE` |

**The global wallet** (§27.13, `specs/003` US7), **sports betting** (§60.4, `specs/024` US2), **the recovered rules** (chapter 66) and **one company** (chapter 65, `specs/010` US6, `specs/013` US6) were added after these readings. A fresh reader in the review role read them and named 14 points that had to change and 11 that could. Examples: a sentence that opened real bets without the five keys, unused tax money flowing back to the pool, two rules that sold by themselves, and a false statement about quantum sizes. The author corrected all 25; nobody else has read the corrections.

**The whole blueprint against the backlog.** Later still, four readers went through chapters 1 to 66 and proposed what no task covered. Together with the blueprint's own lists this gave 431 tasks; [COVERAGE.md](COVERAGE.md) shows where each chapter went. Two other readers in the review role then read the new tasks and named 11 points that had to change and 43 that should. Most were applied; for example, three tasks could have been read as allowing real money or real orders, one example had no task, and a table of tail losses in §19.4 was wrong in its second digit. These corrections were made by the author and checked by the structure script, not read again. The readers did not read every sentence of the appendices against the tasks that cite them.

## The findings that mattered most

| Finding | Correction |
|---|---|
| The worked plan reserved its average exit cost and not the worst one | It reserves $475 and not $190 (§59.4, `WE-35`) |
| Five "independent" keys had three owners in one stream, and a second phone counted as a second person | Each key has its own signer and release. §58.3 states the weakness that stays when one person runs everything |
| A legal answer needed only a name | It needs the adviser's own signature (`specs/022`, AC-021) |
| A decision that always refuses passed every test | All five valid keys must admit a simulated order, and a production value must not compile (AC-022, AC-028) |
| An envelope for a real venue depended on a setting | It cannot be built outside tests (`specs/018`, AC-021) |
| Nothing tested the `PAPER TRADING` label, or that no order control exists | Both are criteria now (`specs/025`, AC-020 and AC-021; `specs/026`, AC-021) |
| Quantum agents, hybrid training, rival world models and network measurement had no work | Each has a criterion and a task (`specs/018`, `019`, `021`) |
| Anyone with a password reset might have added a device | A device needs an existing device, a security key and a wait (`specs/026`, AC-019, AC-020) |

## Thirty areas

*Designed* means: in the blueprint, with requirements, criteria and tasks. *Open* names what documents cannot settle.

| Area | Design | Open |
|---|---|---|
| Original vision | Complete for 141 capabilities | Small ideas in archived notes, see [limits](RECONCILIATION.md#what-this-comparison-could-not-do) |
| Historical blueprints | Reconciled; 15 contradictions settled | `OD-LIVE`, `OD-MOBILE`, `OD-LANGS` |
| Economics | Designed | Real costs of regions and venues (`UNK-40`) |
| Finance | Designed, one life cycle for each class | `OD-ACTIVITIES` |
| Distributed intelligence | Designed, 46 brains and 11 regions | Which regions run first |
| Speed of intelligence | Designed | Nothing measured (`UNK-39`) |
| AI architecture | Designed | `OD-MODELS` |
| Google Quantum AI | Designed, in simulation | `OD-QACCESS`; no advantage is claimed |
| Hybrid training | Designed, one complete run | `OD-LANGS` for Google's Python tools |
| Continuous learning | Designed | Real outcomes do not exist yet |
| Agents | Designed, 21 families and 11 quantum agents | `OD-MODELS` |
| Data | Designed, 74 sources | Licences must be read before use |
| Market connections | Designed, simulated venues only | `OD-LIVE` |
| Trading | Designed | `OD-LIVE` |
| Plans with many legs | Designed, 2 to 20 legs | Real fill rates |
| Financial management | Designed | `OD-PARAMS` |
| Risk | Designed | `OD-PARAMS` |
| Buying companies | Designed | `OD-OUTREACH` |
| Creating companies | Designed | `OD-PARAMS` |
| Scientific discovery | Designed; read in less depth than the rest | — |
| Technology | Designed | `OD-STORE` |
| Desktop environment | Designed: 59 applications, 232 screens, rules and wireframes | Not tried by a person |
| Phone | Designed | `OD-MOBILE`; not tried by a person |
| Network | Designed, with measurement | Nothing measured |
| Security | Designed | An outside security review |
| Reliability | Designed | No recovery drill has run |
| Cost | Limits designed | Prices of regions, data and venues |
| Requirements | 683, each with a criterion and a task | Draft constitution (`OD-CONSTITUTION`) |
| Specifications | 29 packages, structure checked | Checklists wait for a reviewer |
| Engineering backlog | 767 tasks, no cycle | All on hold |

## Is the product ready for continuous development?

**Ready in documents, not switched on.** The first step can start when the owner says so.

| Condition | State |
|---|---|
| A first task that nothing blocks | Yes: [`ALG-AUTH-TYPES-01`](DELIVERY-PLAN.md#the-first-two-tasks), with `ALG-MEMORY-HISTORY-01` |
| Every task has files, criteria, a proof and a way to fail | Yes, 767 of 767 |
| Every task has an issue on hold | See the links in the [delivery plan](DELIVERY-PLAN.md) |
| The engine | Installed and paused. It starts only by the owner's command |
| Automatic merging, deployment, real money | Off. Nothing here changes that |
| Rules ratified | No. The constitution is a draft; the rules in `.claude/rules` are in force |
| Specifications approved by a person | No. 29 packages wait for a reader |

**Sensible order**: read the first package, decide `OD-CONSTITUTION` and `OD-PARAMS`, then start two tasks with automatic merging off. Look at the result before more follow. Decisions about real execution, regions, quantum access and native apps can wait; they hold up three tasks and no early one.

## What was not checked

- No product test was needed by the documents. The three suites that guard paper trading were run: 42 passed, 0 failed.
- Blueprint chapters 1 to 51 were checked when they were written, and now only where Part X touches them.
- Outside facts in Part X carry a grade of evidence. Those marked `[S]` or `[U]` were not read at their source.
- No lawyer, tax adviser, auditor or security firm has read any of this.
