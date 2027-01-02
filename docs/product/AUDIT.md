# Product audit

What exists at commit `95a323da`, measured against `docs/blueprint-v4.md`. Written 2027-01-01 and extended that day and the next, when the blueprint gained Part X with 31 more components. The code has not changed since the baseline. Nothing was changed, deployed or switched on to write it.

**In short.** The repository is a well-tested research system for paper trading. The blueprint describes a whole enterprise. Of its 122 components, none is complete, 103 exist in part, 1 exists but is not connected, and 18 are missing. No component can be called complete, because none meets every duty the blueprint gives it.

## The most important findings

1. **There is no single place that says yes or no.** Limits, approvals and stops exist as separate parts for a trading book. Nothing decides about every action of an enterprise. `ALG-AUTH` builds it, and 420 of 767 tasks wait for its first task.
2. **History can be overwritten.** When a figure is corrected, the store for calculated inputs keeps only the new value, and its own tests expect that. A study of the past can then use knowledge nobody had. `F-EV-08`, `ALG-MEMORY-HISTORY-01`.
3. **Originals are not kept.** What a source sends is converted and then discarded, so a figure cannot be traced back to what was received. `F-EV-03`, `ALG-EVIDENCE-RAW-01`.
4. **Companies, ventures and purchases have almost no code.** 7 of the 27 economy components are missing.
5. **Some tests prove little.** 75 test files named `arch_…` hold 298 tests. 55 of these files only read source text, and 46 accept that a file is missing. `ALG-EVOLVE-GATES-01`.
6. **Some working rules point to files that are gone.** `.claude/rules` names `deploy.yml`, `infra.yml` and `drift.yml`, which are in the archive, and `docs/claude`, which does not exist. `ALG-EVOLVE-RULES-01`.

## How it was judged

| Word | Meaning |
|---|---|
| Verified | Every duty of the component is met and proven by a test that ran |
| Partial | Working code covers a part of the duties |
| Not connected | Code exists and no running path uses it |
| Missing | No usable code was found |

Evidence is code and tests read at the baseline, not a promise in a document. Paths and tests for every row are in [`traceability.yaml`](traceability.yaml) under the finding number. Confidence says how sure the reader was: high when code and tests were read, medium when a part was inferred.

**Second look**: another reader checked 29 of the first 91 components against the code, among them every repair and every duplicate. 25 states held, none was plainly wrong, and 3 were doubtful. One of these, `FN-11`, was raised from missing to partial. `EF-02` and `EC-18` stay missing: only a small script and a record of permissions touch them. The same reader searched again for callers of everything listed under duplicates and removals, and the results agree.

**The 31 components of Part X** were judged by one reader from module descriptions, public types and named tests. Each cited file and test was checked to exist; the tests were not run again. Most of them already have working parts in the regional code, which an earlier version of the blueprint had left out.

**Tests**: the full Rust suite ran here on this code: 13,208 tests run, 13,208 passed, 0 skipped. The portal, landing page and infrastructure tests were not run for this audit; main CI passed (run 53073146498), but skipped those jobs because that change did not touch them. A passing test shows that the code does what its author expected. It does not show that a component does what the blueprint asks, which is why no component is called proven.

## What to keep

These parts are sound. The plans build on them and name them as things that must not get weaker.

- Three separate layers that refuse live trading, and the paper label on screens
- Exact decimal money, UTC time and the hash-chained record (`qip-core`, `qip-storage`)
- 24 tested risk limits with fixtures, and the one-way rule for venue corridors: tighter at once, looser only by a person
- Approval by passkey, bound to the exact content, and separate signing keys for each purpose
- The licence check before a source is used, and removal of evidence that survives a restart
- Reading data as it was known on a date (`qip-mesh`), and the count of trials in research
- A classical baseline beside every quantum run
- Permissions and budgets for agents (`qip-agents`), and the guard for proposals (`qip-agency`)
- The deal calculator (`qip-private-markets`) and the single-writer ledger program (`qip-ledgerd`)

## Repairs, in order

| Order | Repair | Why now | Work |
|---|---|---|---|
| 1 | Keep earlier values when a figure is corrected | Every study of the past rests on it | `ALG-MEMORY-HISTORY-01` |
| 2 | Make written rules point to things that exist | People and agents follow them daily | `ALG-EVOLVE-RULES-01` |
| 3 | Make gates prove something, or remove their claim | A weak test reads as protection | `ALG-EVOLVE-GATES-01` |
| 4 | Send every model call through one door | The cost and labels of some calls are not recorded | `ALG-INQUIRY-ONEDOOR-01` |
| 5 | Let software propose sources and not admit them | Use of data is a decision about rights | `ALG-EVIDENCE-PROPOSE-01` |
| 6 | Take the outbound address list from the source register | Two lists of what may be reached will differ | `ALG-PLATFORM-DOOR-01` |
| 7 | Split the one program that serves the screen, runs the cycle and grants permission | A fault in one part reaches the others | `ALG-COMMAND-SPLIT-01` |

## Duplicates to bring together

| Group | Now | One owner after the change |
|---|---|---|
| Model calls | `qip-ai`, `qip-language-providers`, `qip-frontier-ai` and two direct callers | `ALG-INQUIRY` |
| Weighing evidence | `qip-evidence`, `qip-reasoning-engine` | `ALG-BELIEF` |
| Collecting | `qip-data-finder`, `qip-ingest-fabric`, `scripts/scraper` | `ALG-EVIDENCE` |
| Trust in text | `qip-web-trust`, checks in the ingestion path | `ALG-EVIDENCE` |
| Accounts and periods | `qip-money-engine`, `qip-ledgerd`, treasury | `ALG-LEDGER` |
| Benefit tests | `qip-quantum-profit`, `qip-lifecycle` | `ALG-LAB` |
| Operator screens | `qip-web`, `frontend/portal` | `ALG-COMMAND` |

**Replacement candidates**: none. No part was found that should be thrown away and written again.

**Possible removals**, each only after a person agrees: `scripts/venue-signup` (the blueprint leaves opening accounts to people) and `scripts/send-sms.py` (the message path replaces it). Acceptance tests mention both, so those tests change in the same step. Nothing was removed.

**To check by a person**: the right to publish the design templates in `vendor/templates` (971 files).

## All components

### Experience

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-XP-01` | Command Center | Partial | Extend | Portal works on a phone; figures do not link to evidence | The owner sees numbers without their proof | Standard | medium | [`ALG-COMMAND-HOMEDATA-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/525) [`ALG-COMMAND-HOME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/526) [`ALG-COMMAND-LABEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/532) [`ALG-COMMAND-BRAKE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/529) |
| `F-XP-02` | Command API | Partial | Refactor | One program reads and also acts; roles instead of persons | Acting is not attributable to a person | High | medium | [`ALG-COMMAND-ASK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/527) [`ALG-COMMAND-SEARCH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/528) [`ALG-COMMAND-SPLIT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/533) |
| `F-XP-03` | Notification Dispatcher | Missing | Build | No delivery to a person | An urgent matter can wait unseen | Standard | medium | [`ALG-COMMAND-NOTICES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/530) [`ALG-EFFECT-NOTICE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/428) |
| `F-XP-04` | Approval Console | Partial | Extend | Passkey check exists; no approval screen | A person cannot approve an exact action | Restricted | high | [`ALG-AUTH-APPROVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/413) [`ALG-AUTH-CONSOLE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/414) |
| `F-XP-05` | Narrative Summarizer | Missing | Build | A number finder exists; no summaries | Summaries would be unchecked | Low | medium | [`ALG-COMMAND-SUMMARY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/531) |
| `F-XP-06` | Experience Shell | Partial | Extend | One page at a time; no windows, links or saved workspace | The thread is lost between pages | Standard | high | [`ALG-SHELL-FRAME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/618) [`ALG-SHELL-SAVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/619) |
| `F-XP-07` | Application Registry | Missing | Build | Fixed list of pages; two consoles | Half of the truth in each place | Standard | high | [`ALG-SHELL-OBJECTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/620) [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `F-XP-08` | Global Assistant | Missing | Build | Nothing found | Questions need the right page to be known | High | high | [`ALG-SHELL-PANEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/624) |
| `F-XP-09` | Visualization Engine | Partial | Extend | Charts stand alone and do not lead to proof | The whole cannot be seen | Standard | medium | [`ALG-SHELL-FIGURE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/621) [`ALG-SHELL-PICTURES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/625) |
| `F-XP-10` | Native Mobile Applications | Partial | Extend | Installed web page only; no device keys or notices | The owner, mostly on a phone, gets the smaller part | High | high | [`ALG-MOBILE-CORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/626) [`ALG-MOBILE-PHONE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/627) [`ALG-MOBILE-STOP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/628) [`ALG-MOBILE-NOTICES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/629) [`ALG-MOBILE-OFFLINE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/630) [`ALG-MOBILE-LOST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/631) [`ALG-MOBILE-NATIVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/634) |
| `F-XP-11` | External Portals | Partial | Extend | Public pages only | Outsiders would share a door with the owner | High | medium | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) [`ALG-MOBILE-INVESTOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/633) |

### Evidence

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-EV-01` | Source Registry | Partial | Extend | The outbound list is fixed text, not taken from the register | A removed source can stay reachable | High | high | [`ALG-EVIDENCE-REGISTER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/440) [`ALG-PLATFORM-DOOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/542) |
| `F-EV-02` | Acquisition Scheduler | Partial | Consolidate | Two schedulers, one unused; no adapting to change | Collection costs more than it returns | Standard | medium | [`ALG-EVIDENCE-PACE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/446) |
| `F-EV-03` | Connector Runtime | Partial | Extend | The original bytes are not kept, only their digest | Past results cannot be rebuilt | High | high | [`ALG-EVIDENCE-RAW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/442) |
| `F-EV-04` | Stream Gateway | Partial | Extend | Order is tracked; no checked entrance for pushed messages | Live feeds cannot be trusted | Standard | medium | [`ALG-EVIDENCE-STREAMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/445) |
| `F-EV-05` | Quarantine and Validation | Partial | Consolidate | Two sets of checks, one unused | Hostile input meets fewer checks than planned | High | medium | [`ALG-EVIDENCE-CHECKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/443) |
| `F-EV-06` | Canonicalizer | Partial | Extend | Mapping is code for each connector | A mapping error cannot be replayed away | Standard | medium | [`ALG-EVIDENCE-CONVERT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/444) |
| `F-EV-07` | Evidence Store | Partial | Extend | Originals missing; as-of reads proven in memory only | What was known then is not provable | High | medium | [`ALG-MEMORY-HISTORY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/449) [`ALG-MEMORY-ASOF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/450) |
| `F-EV-08` | Feature and Point-in-Time Service | Partial | Repair | **Defect.** A corrected value replaces the earlier one, and its own tests expect that | Backtests can see the future | High | high | [`ALG-MEMORY-HISTORY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/449) [`ALG-MEMORY-STUDY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/451) |
| `F-EV-09` | Knowledge Graph | Partial | Extend | A wrong merge cannot be undone | Two companies can stay one | Standard | medium | [`ALG-MEMORY-IDENTITY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/453) [`ALG-MEMORY-RELATIONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/454) |
| `F-EV-10` | Memory Service | Partial | Consolidate | Three separate memories; no expiry | Contradicting memories | Standard | medium | [`ALG-MEMORY-MEMORY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/455) |
| `F-EV-11` | Retrieval | Partial | Extend | No filter by rights and company before ranking | Needed before a second company exists | High | medium | [`ALG-MEMORY-SEARCH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/456) |
| `F-EV-12` | Data Discovery Engine | Partial | Refactor | Discovery also approves and retires sources | Software decides what a person should | High | medium | [`ALG-EVIDENCE-PROPOSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/447) |
| `F-EV-13` | Rights and Retention Enforcer | Partial | Consolidate | Rights are split over five places; derived data survives deletion | A takedown stays incomplete | High | medium | [`ALG-EVIDENCE-USES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/441) [`ALG-EVIDENCE-DELETE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/448) |
| `F-EV-14` | Lineage and Catalog | Partial | Extend | No path from a figure back to its source bytes | A figure cannot be defended | Standard | medium | [`ALG-MEMORY-LINEAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/452) |
| `F-EV-15` | Market Data Plane | Partial | Extend | Gaps are marked, but not every reader must obey | A strategy could act on a broken picture | Standard | high | [`ALG-REFLEX-BOOKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/584) [`ALG-REFLEX-SPEED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/590) |
| `F-EV-16` | Instrument and Venue Master | Partial | Extend | Terms are not kept by date | Look-alike contracts and old terms mislead | Standard | medium | [`ALG-REFLEX-TERMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/585) [`ALG-MARKETS-RECORDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/611) |

### Cognition

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-CG-01` | Question Engine | Partial | Extend | Questions come from platform gaps only | Effort goes to the wrong questions | Standard | medium | [`ALG-INQUIRY-QUESTIONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/461) |
| `F-CG-02` | Reasoning Orchestrator | Partial | Consolidate | Several runners; no written brief with dissent | Reasoning stops without a stated rule | High | medium | [`ALG-INQUIRY-RUN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/463) |
| `F-CG-03` | Model Gateway | Partial | Consolidate | Three ways to a model; the one with limits is unused | Cost and privacy rules can be missed | Restricted | medium | [`ALG-INQUIRY-GATEWAY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/459) [`ALG-INQUIRY-ONEDOOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/460) |
| `F-CG-04` | Deterministic Compute | Partial | Extend | No calculation record | A shown number has no proof | Standard | high | [`ALG-INQUIRY-CALC-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/457) [`ALG-INQUIRY-SHOWN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/458) |
| `F-CG-05` | Forecast Engine | Partial | Consolidate | Scoring in several places; no comparison with a dull forecast | Skill is assumed | Standard | medium | [`ALG-BELIEF-FORECAST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/467) |
| `F-CG-06` | Simulation Engine | Partial | Extend | No closed-form checks and no validity labels | A simulation can pass as a fact | Standard | high | [`ALG-LAB-SIMULATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/473) |
| `F-CG-07` | Challenge Engine | Partial | Extend | An objection works as a veto; the author is visible | Challenge is weaker than it looks | Standard | medium | [`ALG-LAB-CHALLENGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/472) |
| `F-CG-08` | Epistemic Ledger | Partial | Consolidate | Belief is kept in several places | A withdrawn claim can live on | High | medium | [`ALG-BELIEF-CLAIMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/464) [`ALG-BELIEF-CONFIDENCE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/465) [`ALG-BELIEF-CORRECT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/466) [`ALG-BELIEF-CONFLICT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/468) |
| `F-CG-09` | Research Lab | Partial | Extend | No registration before the data is released | Negative results are lost | Standard | medium | [`ALG-LAB-REGISTER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/470) [`ALG-LAB-ISOLATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/471) |
| `F-CG-10` | Quantum Workbench | Partial | Extend | No noise and no equal-cost baseline; runs inside the decision cycle | An advantage can be claimed wrongly | Standard | high | [`ALG-LAB-QUANTUM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/474) |
| `F-CG-11` | Intelligence Discovery Engine | Partial | Extend | Looks at the platform, not at decisions | Missing understanding is not noticed | Standard | low | [`ALG-LAB-DISCOVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/475) |
| `F-CG-12` | Causal and Attribution Engine | Partial | Extend | No placebo or negative control | Correlation can pass as cause | Standard | medium | [`ALG-BELIEF-CAUSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/469) |
| `F-CG-13` | Tool Broker | Partial | Extend | Permissions are checked in the same process | Needs a separate door before outside tools are used | Restricted | medium | [`ALG-INQUIRY-TOOLS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/462) |
| `F-CG-14` | Regional Intelligence Node | Partial | Extend | Works alone, but shares few beliefs and lessons | Each region repeats the mistakes of others | High | high | [`ALG-REGION-EXCHANGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/576) [`ALG-REGION-RETURN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/578) |
| `F-CG-15` | Local Intelligence Node | Partial | Extend | No separate local node | Distance inside a region is ignored | Standard | medium | [`ALG-REGION-EXCHANGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/576) [`ALG-REGION-AGING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/574) |
| `F-CG-16` | Brain Registry | Partial | Consolidate | Brains exist in code without one register | Nobody can say who answers what, or how well | Standard | medium | [`ALG-REGION-BRAINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/573) |
| `F-CG-17` | Model Tournament | Partial | Extend | Answers are not sealed; the group is not compared with its best member | Agreement can be copied | Standard | high | [`ALG-TOURNEY-SEAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/579) [`ALG-TOURNEY-SCORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/580) [`ALG-TOURNEY-WEIGHT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/581) [`ALG-TOURNEY-SPREAD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/582) [`ALG-TOURNEY-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/583) |
| `F-CG-18` | Cognitive Compiler | Partial | Extend | Limits are kept in several places and not enforced together | An artifact can run where it was never tested | High | high | [`ALG-REFLEX-PACK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/586) [`ALG-REFLEX-DISTILL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/587) [`ALG-REFLEX-NOWAIT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/588) |
| `F-CG-19` | Hybrid Quantum Orchestrator | Partial | Extend | No Google tools, no labels for kinds of computation | A simulation can be taken for hardware | High | high | [`ALG-QUANTUM-PROBLEM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/591) [`ALG-QUANTUM-LABEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/592) [`ALG-QUANTUM-IMAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/593) [`ALG-QUANTUM-JUDGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/594) [`ALG-QUANTUM-METHODS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/595) [`ALG-QUANTUM-REMOVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/596) |

### Economy

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-EC-01` | General Ledger | Partial | Extend | Books cover paper fills only; no legal entity, period close or reversal | The owner cannot see what the enterprise earned | High | high | [`ALG-LEDGER-BOOKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/432) [`ALG-LEDGER-STREAM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/433) [`ALG-LEDGER-CLOSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/438) |
| `F-EC-02` | Treasury and Cash Buckets | Partial | Extend | No owner buckets, restricted cash or cash forecast | Money needed for a bill can look free | High | high | [`ALG-LEDGER-BUCKETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/434) [`ALG-LEDGER-CASH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/439) [`ALG-LEDGER-WALLET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/655) [`ALG-LEDGER-SUPPLY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/656) |
| `F-EC-03` | Reconciliation | Partial | Extend | No bank, card or invoice lines and no ageing of differences | Errors in money stay unseen | High | high | [`ALG-LEDGER-STATEMENT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/435) |
| `F-EC-04` | Opportunity Engine | Partial | Extend | Market signals only; no comparison with doing nothing in money | Wider opportunities cannot be compared | Standard | medium | [`ALG-ALLOC-RECORD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/482) [`ALG-ALLOC-RESCORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/483) |
| `F-EC-05` | Capital Allocator | Partial | Extend | Allocates a trading book, not companies, products or attention | Uses of money are judged one at a time | High | medium | [`ALG-ALLOC-ALLOCATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/484) |
| `F-EC-06` | Investment Research Workbench | Partial | Extend | The hypothesis is not registered before its data is opened | A lucky result can look like an edge | Standard | high | [`ALG-INVEST-COUNT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/476) [`ALG-INVEST-HONEST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/477) [`ALG-INVEST-RETIRE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/480) |
| `F-EC-07` | Paper Execution Simulator | Partial | Extend | Corporate actions incomplete; no standing comparison with real prices | Paper results can flatter | Restricted | high | [`ALG-INVEST-PAPER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/478) |
| `F-EC-08` | Acquisition Engine | Missing | Build | Nothing found | No pipeline of companies to buy | Standard | high | [`ALG-ACQUIRE-DEAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/490) [`ALG-ACQUIRE-BRIEF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/493) |
| `F-EC-09` | Valuation | Partial | Extend | One valuation for one buyer; no price ceiling for each limit | The highest safe price is unknown | High | high | [`ALG-ACQUIRE-EARNINGS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/487) |
| `F-EC-10` | Financing | Partial | Extend | One loan shape; no combined structures, covenants or stress over time | A deal can pass on paper and fail on debt | High | medium | [`ALG-ACQUIRE-STRUCTURE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/488) [`ALG-ACQUIRE-STRESS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/489) |
| `F-EC-11` | Diligence Room | Missing | Build | Nothing found | Documents of a target cannot be handled | High | high | [`ALG-ACQUIRE-ROOM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/491) |
| `F-EC-12` | Venture Studio | Missing | Build | Nothing found | Products cannot be tested and stopped early | Standard | high | [`ALG-VENTURE-STOP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/501) [`ALG-VENTURE-DEMAND-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/502) [`ALG-VENTURE-ECONOMICS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/503) [`ALG-VENTURE-TRANCHE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/504) [`ALG-VENTURE-ROUTES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/505) |
| `F-EC-13` | Portfolio Operating System | Missing | Build | Nothing found | Owned companies cannot be improved with proof | Standard | high | [`ALG-OPERATE-IMPROVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/496) [`ALG-OPERATE-SERVICES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/497) [`ALG-OPERATE-WALL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/494) [`ALG-OPERATE-GROWTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/498) [`ALG-OPERATE-KEEP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/499) |
| `F-EC-14` | Consolidation and Reporting | Missing | Build | Nothing found; an unused period-close module can be reused | No group accounts | High | medium | [`ALG-OPERATE-GROUP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/495) [`ALG-OPERATE-COVENANTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/500) |
| `F-EC-15` | Private Fund Engine | Partial | Extend | A horizon check exists; no calls, distributions or return measures | Commitments to funds are not reserved | Standard | medium | [`ALG-INVEST-FUNDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/481) |
| `F-EC-16` | FinOps Controller | Partial | Extend | Decision costs are counted; no invoices and no forecast | Spending is known too late | Standard | high | [`ALG-ALLOC-COST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/485) [`ALG-ALLOC-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/486) |
| `F-EC-17` | Counterparty Intelligence | Missing | Build | Nothing found | Buyers, sellers and lenders are not remembered | Standard | medium | [`ALG-ACQUIRE-PARTIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/492) |
| `F-EC-18` | Entity and Ownership Registry | Missing | Build | Only a record of permissions for each entity; no owners and no signers | Who owns and who may sign is not recorded | High | medium | [`ALG-LEDGER-ENTITIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/437) |
| `F-EC-19` | Obligation Calendar | Partial | Extend | A reading interface only; no register of duties | A filing or payment can be missed | High | medium | [`ALG-LEDGER-DUTIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/436) |
| `F-EC-20` | Opportunity Graph | Partial | Extend | Edges have no age limit or proof of equality | Old prices look like profit | Standard | high | [`ALG-PLANS-EDGES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/605) [`ALG-PLANS-VALUE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/606) |
| `F-EC-21` | Multi-leg Plan Engine | Partial | Extend | Failure in the middle has one answer, and is not in the value | Expected gain is too high | High | high | [`ALG-PLANS-EXITS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/608) [`ALG-PLANS-TWO-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/609) [`ALG-PLANS-COMPARE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/610) |
| `F-EC-22` | Strategy Runtime | Partial | Extend | No limit for better-informed traders or announcements | Quotes would be picked off | High | medium | [`ALG-REFLEX-QUOTE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/589) [`ALG-REFLEX-PACK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/586) |
| `F-EC-23` | Hedging Engine | Partial | Extend | Sees the trading book only | One risk in three books stays hidden | High | medium | [`ALG-MARKETS-EXPOSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/614) [`ALG-MARKETS-HEDGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/615) |
| `F-EC-24` | Commerce Engine | Partial | Extend | Value uses single figures | Slow or returned goods surprise | Standard | medium | [`ALG-MARKETS-LOTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/616) [`ALG-MARKETS-DESIGN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/617) |
| `F-EC-25` | Position and Settlement Ledger | Partial | Extend | Two views instead of four | A wrong position can be built on | High | medium | [`ALG-EXECUTE-VIEWS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/602) |
| `F-EC-26` | Liquidity and Collateral Manager | Partial | Extend | Money on its way is not told apart | A plan can wait for money it thinks it has | High | medium | [`ALG-PLANS-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/607) [`ALG-LEDGER-WALLET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/655) [`ALG-LEDGER-SUPPLY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/656) [`ALG-LEDGER-TIMING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/660) |
| `F-EC-27` | Capital Manager | Partial | Extend | One way is priced at a time; roads, currencies, lenders and new places are not compared | Money takes a dear or late road, and a loan is judged alone | High | medium | [`ALG-TREASURY-ROADS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1138) [`ALG-TREASURY-CURRENCY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1139) [`ALG-TREASURY-LOOKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1140) [`ALG-TREASURY-AVOID-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1141) [`ALG-TREASURY-FINDER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1142) [`ALG-TREASURY-ASSETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1143) [`ALG-TREASURY-PLACES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1144) [`ALG-TREASURY-TYPES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1145) [`ALG-TREASURY-PLATFORMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1146) [`ALG-TREASURY-SIGNS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1147) [`ALG-TREASURY-MORNING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1148) [`ALG-TREASURY-MOVES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1149) [`ALG-TREASURY-VIEWS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1150) [`ALG-TREASURY-FOREIGN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1151) [`ALG-TREASURY-OFFERS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1152) [`ALG-TREASURY-QUESTIONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1153) [`ALG-TREASURY-CALLS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1154) [`ALG-TREASURY-LADDER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1155) [`ALG-TREASURY-DANGERS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1156) [`ALG-TREASURY-YEAR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1157) [`ALG-TREASURY-FORMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1158) [`ALG-TREASURY-PAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1159) [`ALG-TREASURY-MANDATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1161) [`ALG-TREASURY-NETWORK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1162) [`ALG-TREASURY-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1163) [`ALG-TREASURY-ENGINE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1164) [`ALG-TREASURY-FLOWDAY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1165) [`ALG-TREASURY-CHAINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1166) [`ALG-TREASURY-COINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1167) [`ALG-TREASURY-POOLS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1168) [`ALG-TREASURY-RULES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1169) [`ALG-TREASURY-BREAKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1170) [`ALG-TREASURY-LOTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1171) [`ALG-TREASURY-FLOWPAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1172) [`ALG-TREASURY-ASK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1173) [`ALG-TREASURY-SIZE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1174) [`ALG-TREASURY-GIVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1175) [`ALG-TREASURY-SPREAD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1176) [`ALG-TREASURY-CLOCK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1177) [`ALG-TREASURY-SETTING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1178) [`ALG-TREASURY-GROW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1179) [`ALG-TREASURY-TAXES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1180) [`ALG-TREASURY-REMAINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1181) [`ALG-TREASURY-LESSONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1182) [`ALG-TREASURY-CAPDAY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1183) [`ALG-TREASURY-WHYPAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1184) [`ALG-TREASURY-PURSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1185) [`ALG-TREASURY-CHAIN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1186) [`ALG-TREASURY-RARE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1187) [`ALG-TREASURY-BANKED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1188) [`ALG-TREASURY-EVERY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1189) [`ALG-TREASURY-PICTURE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1190) [`ALG-TREASURY-SOLVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1191) [`ALG-TREASURY-LEADER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1192) [`ALG-TREASURY-PATTERNS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1193) [`ALG-TREASURY-REGRET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1194) [`ALG-TREASURY-PLUG-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1195) [`ALG-TREASURY-INVENTED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1196) [`ALG-TREASURY-ARRIVALS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1197) [`ALG-TREASURY-CONNECT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1198) [`ALG-TREASURY-MOVEPROOF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1199) [`ALG-TREASURY-SHEETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1200) [`ALG-TREASURY-OWNPURSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1201) [`ALG-TREASURY-VENUEBOOK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1202) [`ALG-TREASURY-FAMILY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1203) [`ALG-TREASURY-MAKER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1206) [`ALG-TREASURY-SAMEITEM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1207) [`ALG-TREASURY-WATCH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1208) [`ALG-TREASURY-ORDERHALF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1204) [`ALG-TREASURY-LIBBOX-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1205) |

### Authority

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-AU-01` | Policy Decision Point | Partial | Extend | Two answers only; rules are code | No way to say that a person must decide | High | medium | [`ALG-AUTH-POLICY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/406) [`ALG-AUTH-SERVICE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/408) |
| `F-AU-02` | Risk Engine | Partial | Extend | 24 tested limits for a trading book; not for the enterprise | Limits do not see most risks | Restricted | high | [`ALG-AUTH-LIMITS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/407) [`ALG-AUTH-BALANCES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/422) [`ALG-ASSURE-SECOND-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/524) |
| `F-AU-03` | Warrant Service | Partial | Extend | Standing grants; no permission for one action | An approval is wider than the action | Restricted | medium | [`ALG-AUTH-TYPES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/405) [`ALG-AUTH-WARRANT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/412) [`ALG-AUTH-ENVELOPE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/416) [`ALG-AUTH-STORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/419) [`ALG-AUTH-STANDING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/421) [`ALG-AUTH-MODEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/420) |
| `F-AU-04` | Limits Registry | Partial | Extend | Tightening and loosening differ in one corridor only | No common record of who changed a limit | Restricted | medium | [`ALG-AUTH-CHANGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/417) |
| `F-AU-05` | Halt Controller | Partial | Extend | Kill switch and incident halts exist; no ordered levels and no proof that all stopped | The owner cannot be sure that it stopped | Restricted | high | [`ALG-AUTH-HALT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/409) [`ALG-AUTH-HALTREAD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/410) [`ALG-AUTH-HALTJOIN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/411) |
| `F-AU-06` | Budget Governor | Partial | Extend | Budgets in four places; no total | Small costs add up unseen | High | medium | [`ALG-AUTH-BUDGET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/415) |
| `F-AU-07` | Protected Objective Registry | Missing | Build | Nothing found | The purpose could be changed quietly | Restricted | medium | [`ALG-AUTH-OBJECTIVES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/418) |
| `F-AU-08` | Independent Pre-trade Risk Gate | Partial | Extend | The judge lives in the same program as the strategy | One fault can pass both | Restricted | high | [`ALG-EXECUTE-KEYS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/598) [`ALG-EXECUTE-CHECK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/599) |
| `F-AU-09` | Capital Grant Service | Partial | Extend | An envelope is full until it ends | A lost region keeps full limits too long | High | high | [`ALG-REGION-AGING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/574) [`ALG-REGION-TOTAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/575) |
| `F-AU-10` | Legal Eligibility Service | Partial | Extend | Three partial answers, none signed by an adviser | Software could seem to answer a legal question | High | medium | [`ALG-EXECUTE-LAW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/603) |

### Effects

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-EF-01` | Effect Gateway | Partial | Extend | A guard before one adapter; no permit check and no receipt | An action could repeat or go unrecorded | Restricted | medium | [`ALG-EFFECT-CORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/423) [`ALG-EFFECT-GATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/424) [`ALG-EFFECT-SERVICE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/425) |
| `F-EF-02` | Communications Adapter | Missing | Build | Drafts only; nothing is sent | Messages stay manual | High | medium | [`ALG-EFFECT-MESSAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/427) |
| `F-EF-03` | Production Execution Gateway | Partial | Extend | **Meant to be absent, and it is.** The controls it would need are not proven together, and no running check proves the absence | Absence is assumed after deployment | Restricted | high | [`ALG-EFFECT-ABSENCE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/431) [`ALG-INVEST-WALL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/479) [`ALG-EXECUTE-KEYS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/598) [`ALG-EXECUTE-JOURNEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/604) |
| `F-EF-04` | Procurement Adapter | Missing | Build | Nothing found | Subscriptions are bought by hand | High | high | [`ALG-EFFECT-BUY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/430) |
| `F-EF-05` | Deployment Adapter | Partial | Extend | Rehearsed in memory; never a real environment | No proof that a bad release goes back | High | medium | [`ALG-EFFECT-DEPLOY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/429) |
| `F-EF-06` | Receipt Reconciler | Partial | Extend | Compares simulated custody only | An action without a record stays unseen | High | medium | [`ALG-EFFECT-RECON-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/426) |
| `F-EF-07` | Venue Adapter Host | Partial | Extend | Silence of a venue is not a state of its own | An order could be sent twice | Restricted | high | [`ALG-EXECUTE-ORDERS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/600) [`ALG-EXECUTE-SUITE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/601) [`ALG-EXECUTE-JOURNEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/604) |
| `F-EF-08` | Banking, Custody and Payment Host | Missing | Build | **Meant to be absent, and it is** | None while money movement stays with people | Restricted | high | [`ALG-EFFECT-ABSENCE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/431) [`ALG-EXECUTE-VIEWS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/602) |

### Evolution

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-EL-01` | Capability Registry | Partial | Extend | Two partial lists; no cost or contribution | Nobody knows which abilities earn their place | Standard | medium | [`ALG-EVOLVE-CAPS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/509) |
| `F-EL-02` | Improvement Orchestrator | Partial | Extend | Gaps from the platform only; effect not measured | Improvement without proof | Standard | high | [`ALG-EVOLVE-ITEMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/510) |
| `F-EL-03` | Technology Radar | Not connected | Build | A crate nothing calls | New technology is judged by claims | Low | medium | [`ALG-EVOLVE-ITEMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/510) |
| `F-EL-04` | Engineering Workbench | Partial | Extend | Works and is paused; no proof yet that a repair's test failed before | A repair can prove nothing | High | high | [`ALG-EVOLVE-GATES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/512) |
| `F-EL-05` | Candidate Registry | Partial | Extend | Each crate has its own ladder | No single answer to what was promoted and why | Standard | medium | [`ALG-EVOLVE-PROMOTE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/506) [`ALG-EVOLVE-CLASSIFY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/507) [`ALG-EVOLVE-RETURN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/508) |
| `F-EL-06` | Training Orchestrator | Partial | Extend | A reason is required; rights and overlap are not checked at start | Training on data without permission | High | medium | [`ALG-EVOLVE-TRAIN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/515) |
| `F-EL-07` | Model Registry | Partial | Extend | No bought models, terms or retirement dates | A model can disappear without a successor | Standard | high | [`ALG-EVOLVE-MODELS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/514) |
| `F-EL-08` | Build and Provenance Pipeline | Partial | Extend | Images build; no signature or origin check proven | The origin of running software is not provable | High | medium | [`ALG-EVOLVE-BUILD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/513) |
| `F-EL-09` | Architecture Governor | Partial | Repair | Many structural tests only read source text; 46 of 75 files pass when the file they read is missing | Rules can be broken unseen | Standard | high | [`ALG-EVOLVE-RULES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/511) |
| `F-EL-10` | Outcome Learning Loop | Partial | Extend | Luck is not separated; effects of lessons are not reviewed | The platform can learn from noise | High | high | [`ALG-LEARN-OUTCOMES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/635) [`ALG-LEARN-CAUSES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/636) [`ALG-LEARN-LESSONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/637) [`ALG-LEARN-CONTRACTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/638) [`ALG-LEARN-FAMILIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/639) [`ALG-LEARN-MONTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/640) |
| `F-EL-11` | Expansion Engine | Partial | Extend | Finds gaps and ranks them, then stops; eight fixed ways to earn | A chance nobody listed is not followed up | High | high | [`ALG-EXPAND-TRIGGERS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/646) [`ALG-EXPAND-WAYS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/647) [`ALG-EXPAND-TICKET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/648) [`ALG-EXPAND-HOLD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/649) [`ALG-EXPAND-MANDATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/650) [`ALG-EXPAND-ROUNDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/651) [`ALG-EXPAND-EARNED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/652) [`ALG-EXPAND-PAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/653) |

### Assurance

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-AS-01` | Sealed Evaluation Vault | Missing | Build | Nothing found; query budgets can be reused | Work could be tuned to its own test | High | medium | [`ALG-ASSURE-VAULT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/517) |
| `F-AS-02` | Independent Evaluator | Partial | Extend | Judges run beside the authors | A verdict is not independent | High | medium | [`ALG-ASSURE-JUDGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/518) |
| `F-AS-03` | Audit Archive | Partial | Extend | Hash chain shows tampering; no second signature or witness | Needs an outside proof of date | High | high | [`ALG-ASSURE-SEAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/521) |
| `F-AS-04` | Control Test Runner | Partial | Extend | Game days run in memory | Controls are believed, not tested | High | medium | [`ALG-ASSURE-CONTROLS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/516) [`ALG-ASSURE-PROBES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/520) |
| `F-AS-05` | Promotion Attestor | Partial | Extend | Signing for each class exists; not bound to a purpose and an end date | A signature could be used for something else | High | medium | [`ALG-ASSURE-ATTEST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/519) |
| `F-AS-06` | Recovery Verifier | Partial | Extend | Restore refuses a mismatch; no rehearsal and no timing | Recovery time is a guess | Standard | medium | [`ALG-ASSURE-RESTORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/522) |
| `F-AS-07` | Integrity Monitor | Missing | Build | Nothing found | A quiet change stays unnoticed | High | medium | [`ALG-ASSURE-WATCH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/523) |

### Foundation

| Finding | Component | State | Next | What is missing | If left | Risk | Sure | Work |
|---|---|---|---|---|---|---|---|---|
| `F-FN-01` | Organization and Project Factory | Partial | Extend | Described; no daily comparison with what is live | The layout can drift | High | medium | [`ALG-PLATFORM-DRIFT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/543) [`ALG-PLATFORM-LAYOUT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/541) |
| `F-FN-02` | Network Fabric | Partial | Extend | Described; never tried out | Separation is unproven | High | medium | [`ALG-PLATFORM-LAYOUT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/541) |
| `F-FN-03` | Egress Gateway | Partial | Extend | Described; the list is fixed and has no size limit | See EV-01 | High | medium | [`ALG-PLATFORM-DOOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/542) |
| `F-FN-04` | Ingress Edge | Partial | Extend | Described; the number of entrances is not checked | An extra entrance can appear | High | medium | [`ALG-PLATFORM-LAYOUT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/541) |
| `F-FN-05` | Identity Fabric | Partial | Extend | No key files; operators share role tokens | Actions are not tied to persons | High | medium | [`ALG-PLATFORM-ACCOUNTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/537) [`ALG-COMMAND-SPLIT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/533) |
| `F-FN-06` | Account Registry | Missing | Build | Nothing found | An account or a renewal is forgotten | Standard | medium | [`ALG-PLATFORM-ACCOUNTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/537) |
| `F-FN-07` | Secrets and Keys | Partial | Extend | Secrets arrive as files; no tested replacement | A change of a secret can interrupt work | Restricted | medium | [`ALG-PLATFORM-SECRETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/538) [`ALG-PLATFORM-BREAKGLASS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/545) |
| `F-FN-08` | Telemetry Pipeline | Partial | Extend | Traces and objectives exist; silence is not a failure | A blind system looks healthy | Standard | medium | [`ALG-PLATFORM-TRACE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/539) [`ALG-PLATFORM-SILENCE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/540) |
| `F-FN-09` | Backup and Restore | Partial | Extend | Snapshots described; no separate copy shown | One mistake could reach the copies | High | low | [`ALG-PLATFORM-COPIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/544) |
| `F-FN-10` | Event Backbone and Schema Registry | Partial | Refactor | Two envelopes; dead letters have no owner | Lost messages go unnoticed | High | medium | [`ALG-PLATFORM-OUTBOX-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/535) [`ALG-PLATFORM-DEADLETTER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/536) |
| `F-FN-11` | Workflow Runtime | Partial | Extend | Resumable steps in two places; nothing for months of waiting | Long work stops at a restart | Standard | low | [`ALG-PLATFORM-WORKFLOW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/534) |
| `F-FN-12` | Environment Manager | Partial | Extend | Environment is a setting, not part of each record | Results from different places can mix | High | medium | [`ALG-EXECUTE-LABEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/597) |
| `F-FN-13` | Regional Fabric and Time | Partial | Extend | Not every time carries its error | A false order of events | Standard | high | [`ALG-REGION-TIME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/577) |

## All code

6,231 files at the baseline. Every one is assigned to a crate or a group; none is left over. The file counts are in `traceability.yaml`.

44 extend, 18 keep, 9 consolidate, 4 refactor, 2 investigate, 2 repair of 79 crates. 2 crates serve goals the blueprint does not have; they stay as they are until `OD-DIRECTION` is decided. Before Part X there were 15; the revised blueprint now has a place for 13 of them. 5 are used by no other crate.

| Crate | Feature | Role | Next | Note |
|---|---|---|---|---|
| `libs/qip-agents` | `ALG-INQUIRY` | target | Extend | permissions and budgets for agents |
| `libs/qip-ai` | `ALG-INQUIRY` | target | Extend | models, retrieval, number finder; registry goes to ALG-EVOLVE |
| `libs/qip-compliance` | `ALG-AUTH` | control | Extend | approvals, incidents, attestation |
| `libs/qip-confidential` | `ALG-ASSURE` | target | Extend | bounded release of private results |
| `libs/qip-contracts` | `ALG-PLATFORM` | foundation | Keep | shared vocabulary used by 48 crates |
| `libs/qip-core` | `ALG-PLATFORM` | foundation | Keep | exact decimals, time, secrets as files |
| `libs/qip-events` | `ALG-PLATFORM` | foundation | Refactor | one envelope and one schema check |
| `libs/qip-evidence` | `ALG-BELIEF` | target | Consolidate | one weighing of evidence |
| `libs/qip-financial` | `ALG-MARKETS` | target | Extend | wide instrument model, goods and resale; part of Part X |
| `libs/qip-market` | `ALG-INVEST` | target | Keep | market data types |
| `libs/qip-numerics` | `ALG-INQUIRY` | foundation | Extend | the calculation service |
| `libs/qip-observability` | `ALG-PLATFORM` | foundation | Extend | traces, metrics, objectives |
| `libs/qip-peer` | `ALG-REGION` | target | Extend | cell-to-cell protocol, reused |
| `libs/qip-portfolio` | `ALG-INVEST` | target | Keep | positions in exact decimals |
| `libs/qip-quantum` | `ALG-LAB` | target | Extend | classical baseline beside every run |
| `libs/qip-risk` | `ALG-AUTH` | control | Extend | limits checked before an action |
| `libs/qip-storage` | `ALG-PLATFORM` | foundation | Extend | store ports and the hash chain |
| `libs/qip-tls` | `ALG-PLATFORM` | foundation | Keep | TLS through an audited crate |
| `libs/qip-transport` | `ALG-PLATFORM` | foundation | Keep | HTTP client and server with timeouts |
| `services/qip-agency` | `ALG-EFFECT` | target | Extend | proposals, guard, drafts |
| `services/qip-brokers` | `ALG-INVEST` | target | Keep | simulated and sandbox venues only |
| `services/qip-capital` | `ALG-ALLOC` | target | Extend | reservations and allocation |
| `services/qip-capital-fabric` | `ALG-PLANS` | target | Extend | corridors, settlement days and the gate that only refuses |
| `services/qip-chain` | `ALG-MARKETS` | independent | Investigate | on-chain data; cryptocurrency is a market in the blueprint, a chain of our own is not |
| `services/qip-cost-router` | `ALG-ALLOC` | target | Extend | cost of a decision, cheapest route |
| `services/qip-daily-mandate` | `ALG-INVEST` | independent | Investigate | daily profit goal; conflicts with the blueprint's objective |
| `services/qip-data-finder` | `ALG-EVIDENCE` | target | Refactor | licence gate; must propose and not decide |
| `services/qip-entity-resolution` | `ALG-MEMORY` | target | Extend | one identity for each company or person |
| `services/qip-evolution` | `ALG-LAB` | target | Extend | challengers and promotion |
| `services/qip-execution-engine` | `ALG-INVEST` | target | Keep | paper execution |
| `services/qip-expansion` | `ALG-EXPAND` | target | Extend | gaps and curriculum |
| `services/qip-frontier-ai` | `ALG-INQUIRY` | unused | Consolidate | one model gateway; nothing calls it today |
| `services/qip-ingest-fabric` | `ALG-EVIDENCE` | unused | Consolidate | crawl budget and frontier; nothing calls it today |
| `services/qip-language-providers` | `ALG-INQUIRY` | target | Consolidate | behind the one gateway |
| `services/qip-learning-engine` | `ALG-BELIEF` | target | Extend | scoring of outcomes |
| `services/qip-lifecycle` | `ALG-LAB` | target | Extend | evidence gates, trial count |
| `services/qip-market-ingestion` | `ALG-EVIDENCE` | target | Extend | collectors, quarantine |
| `services/qip-mesh` | `ALG-MEMORY` | target | Extend | as-of ports |
| `services/qip-money-engine` | `ALG-LEDGER` | unused | Consolidate | period close and buckets; nothing calls it today |
| `services/qip-opportunity-engine` | `ALG-ALLOC` | target | Extend | opportunity records |
| `services/qip-optimization-engine` | `ALG-ALLOC` | target | Extend | classical solver; quantum use waits for OD-QUANTUM |
| `services/qip-portfolio-engine` | `ALG-INVEST` | target | Keep | sizing under limits |
| `services/qip-prediction` | `ALG-MARKETS` | target | Extend | event contracts |
| `services/qip-private-markets` | `ALG-ACQUIRE` | target | Extend | deal calculator |
| `services/qip-quantum-profit` | `ALG-LAB` | unused | Consolidate | benefit test; nothing calls it today |
| `services/qip-reasoning-engine` | `ALG-INQUIRY` | target | Consolidate | reasoning and its attack step |
| `services/qip-release-assurance` | `ALG-ASSURE` | target | Extend | game days, restore |
| `services/qip-risk-engine` | `ALG-AUTH` | control | Extend | autonomy level, halt |
| `services/qip-simulation-engine` | `ALG-LAB` | target | Extend | simulation and baselines |
| `services/qip-streaming` | `ALG-EVIDENCE` | target | Extend | stream envelope |
| `services/qip-survival` | `ALG-AUTH` | control | Extend | survival rules in capital checks |
| `services/qip-telemetry-drain` | `ALG-PLATFORM` | foundation | Keep | one exporter of telemetry |
| `services/qip-training` | `ALG-EVOLVE` | target | Extend | reason for each training run |
| `services/qip-treasury` | `ALG-LEDGER` | target | Extend | money buckets |
| `services/qip-twin` | `ALG-LAB` | target | Extend | what would have happened |
| `services/qip-web-trust` | `ALG-EVIDENCE` | unused | Consolidate | checks against poisoning; nothing calls it today |
| `services/qip-world-model` | `ALG-MEMORY` | target | Repair | a correction overwrites the earlier value |
| `runtime/qip-desk-ship` | `ALG-LEDGER` | target | Keep | fills carried to the ledger |
| `runtime/qip-kernel` | `ALG-INVEST` | target | Keep | the existing decision cycle |
| `apps/qip-api` | `ALG-COMMAND` | target | Refactor | reading and acting in one process |
| `apps/qip-cli` | `ALG-COMMAND` | target | Keep | operator commands |
| `apps/qip-deepbrain` | `ALG-INVEST` | target | Keep | slow path of the cycle |
| `apps/qip-edge-node` | `ALG-REGION` | target | Extend | regional node; paper only |
| `apps/qip-fabricd` | `ALG-PLATFORM` | foundation | Refactor | broker behind one envelope |
| `apps/qip-fastbrain` | `ALG-INVEST` | target | Keep | fast path of the cycle |
| `apps/qip-ledgerd` | `ALG-LEDGER` | target | Extend | the only writer of the ledger |
| `apps/qip-web` | `ALG-COMMAND` | target | Consolidate | second operator interface beside the portal |
| `edge/qip-arbitrage` | `ALG-PLANS` | target | Extend | graph, search and plans up to 20 legs |
| `edge/qip-edge` | `ALG-REGION` | target | Extend | regional cell; structurally paper only |
| `edge/qip-feature-dag` | `ALG-REFLEX` | target | Extend | shared features for fast paths |
| `edge/qip-orderbook` | `ALG-REFLEX` | target | Extend | order books with gap marks |
| `edge/qip-peer-link` | `ALG-REGION` | target | Extend | link between regional nodes |
| `edge/qip-protocols` | `ALG-REFLEX` | target | Extend | venue decoders |
| `edge/qip-routing` | `ALG-EXECUTE` | target | Extend | routing among simulated venues |
| `edge/qip-sequencing` | `ALG-EVIDENCE` | target | Keep | gaps and order in streams |
| `edge/qip-strategy` | `ALG-REFLEX` | target | Extend | bounded strategy language |
| `agents/qip-investment-agents` | `ALG-INVEST` | target | Keep | specialists of the decision cycle |
| `quant/qip-quant` | `ALG-INVEST` | target | Keep | signals and factors |
| `tests/qip-acceptance` | `ALG-EVOLVE` | target | Repair | weak source-text suites |

| Other files | Feature | Kind | Next | Note |
|---|---|---|---|---|
| Rust workspace settings | `ALG-PLATFORM` | shipped | Keep | pinned toolchain and dependency rules |
| Portal tests | `ALG-COMMAND` | test | Keep | behavior a person would notice |
| Portal | `ALG-COMMAND` | shipped | Extend | the phone app is this portal |
| Public site tests | `ALG-COMMAND` | test | Keep | - |
| Public site | `ALG-COMMAND` | shipped | Keep | outside the target; harmless, no change planned |
| Shared browser packages | `ALG-COMMAND` | shipped | Keep | tokens, UI, API client |
| Terraform tests | `ALG-PLATFORM` | test | Keep | - |
| Cloud layout (Terraform) | `ALG-PLATFORM` | shipped | Extend | written, not confirmed as live |
| Delivery manifests (Kargo, Argo CD) | `ALG-EFFECT` | shipped | Extend | promotion steps and gates |
| Images | `ALG-EVOLVE` | shipped | Extend | pinned by digest |
| Egress proxy, broker and trust settings | `ALG-PLATFORM` | shipped | Extend | allow-list must come from the source register |
| Worker fleet and edge notes | `ALG-PLATFORM` | shipped | Investigate | fleet and edge nodes are not in the target |
| Engineering engine | `ALG-EVOLVE` | engineering | Extend | paused; author cannot approve |
| Agent guards and worker tools | `ALG-EVOLVE` | engineering | Consolidate | overlaps with the engine |
| Game-day drills | `ALG-ASSURE` | engineering | Extend | drills without real effects |
| Checks after deployment | `ALG-EFFECT` | engineering | Extend | become evidence of a deployment |
| Python scraper | `ALG-EVIDENCE` | shipped | Consolidate | calls a model outside the gateway |
| Venue sign-up helper | `ALG-EVIDENCE` | engineering | Retire candidate | the target leaves opening accounts to people |
| Text-message sender | `ALG-EFFECT` | engineering | Retire candidate | replaced by the message path once it exists |
| Repository checks and cloud scripts | `ALG-EVOLVE` | engineering | Keep | secret, dependency and manifest checks |
| Workflows and repository rules | `ALG-EVOLVE` | engineering | Keep | one required gate |
| Agent rules, skills, Spec Kit | `ALG-EVOLVE` | engineering | Repair | rules name workflows that are archived |
| Reference data and paper plans | `ALG-EVIDENCE` | shipped | Keep | synthetic |
| Archived documents | - | excluded | - | history; closed to agents by rule |
| Archived workflows | - | excluded | - | history |
| Licensed design templates | - | excluded | Investigate | reference only, never shipped; check the right to publish them |
| Blueprint and prompts | - | governing | Keep | the target itself |
| Root files | `ALG-EVOLVE` | engineering | Keep | - |

## Where the blueprint disagrees with itself or with the repository

| Point | Used in the specifications |
|---|---|
| The model registry is `EL-05` in §35.5 and `EL-07` in Appendix A | Appendix A |
| `EC-04` says thirty classes of opportunity; §24.2 lists forty | Forty |
| A verified saving is defined differently in §30.4 and in `EC-13` | The stricter one |
| `AS-07` may never repair, but the failure register says drift is reverted at once | Exposure stops at once; the signed value returns after one approval |
| A managed message service, six projects and eight programs, against the repository's own broker and its present layout | The repository's parts stay; a change is a separate decision |
| A daily profit goal in the code, against the blueprint's yearly objective | `OD-DIRECTION` |
| A blockchain of our own is left out; cryptocurrency is a market; `qip-chain` reads chains | `ALG-MARKETS`; its use waits for `OD-DIRECTION` |
| The blueprint designs real execution, off; the code and ADR 0003 refuse it | The code rule holds. `OD-LIVE` |
| The blueprint wants native phone apps; `frontend/mobile/README.md` says an installed web page | The web page first; `OD-MOBILE` |
| The blueprint uses Python in the laboratory; the rule is Rust everywhere but the browser | In-tree methods first; `OD-LANGS` |
| OpenTofu, against Terraform 1.9.8 in the repository | Terraform; `OD-ADR` |

## What this audit could not establish

- What is applied in Google Cloud today. No cloud account was read.
- Whether the BigQuery adapter has ever run against the real service.
- How the 13 declared zones map to the blueprint's six projects.
- What the archived decision records say. `docs/archive` is closed to agents by the repository's own settings.
- Whether tests that need a cloud, a venue or hardware would pass.
