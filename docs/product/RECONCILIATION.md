# What earlier blueprints wanted, and where it is now

Written 2027-01-01 for the blueprint with Part X. Generated from the specifications, the audit records and a hand-written list of capabilities. Regenerate it instead of editing the tables.

**In short.** 160 capabilities were compared. Version 4 had lost 55 of them and reduced 49. 34 were covered, and 22 were new in version 4. Every one now has a place in the blueprint, a specification, a task and acceptance criteria. A place in the design is not working software: **none of the 122 components is complete in the code.**

| Question | File |
|---|---|
| The full matrix, with all columns | [capability-matrix.csv](capability-matrix.csv) |
| What the code does today | [AUDIT.md](AUDIT.md) |
| What is decided and what is open | [PRD.md](PRD.md#10-open-owner-decisions) |

## How to read the table

| Word | Meaning |
|---|---|
| Lost | Version 4 did not mention it, or excluded it |
| Reduced | Version 4 kept a smaller form |
| Restored | Brought back in the form the earlier design wanted |
| Expanded | Brought back or kept, and made larger |
| Improved | Same aim, stronger method |
| Changed | Same aim, different solution; the reason is in the decisions below |
| Kept | Version 4 already had it, and it stays |

Sources: ADR 0769 and 0768, blueprints v10.1, v12, v13, v14 and the draft v15, version 4, the code and its tests, the issues, the directive of 1 January 2027, and the owner’s instruction of the same day.

## Capabilities

### Purpose and economy

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-001` | One governing vision, no capability removed for cost | ADR 0769, v14 | Reduced | Restored | §52.1, §52.2 | [`ALG-EVOLVE-CAPS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/509) |
| `CAP-002` | Six engines of value under one allocator | v13, v14, ADR 0769 | Reduced | Restored | §52.3, §28 | [`ALG-ALLOC-RECORD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/482) [`ALG-ALLOC-ALLOCATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/484) |
| `CAP-003` | Capital allocation across all uses | v12, v13, v4 | Covered | Expanded | §28, §62.8 | [`ALG-ALLOC-ALLOCATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/484) [`ALG-ALLOC-COST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/485) [`ALG-ALLOC-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/486) |
| `CAP-004` | Opportunity register with a do-nothing comparison | v12, v4 | Covered | Kept | §24 | [`ALG-ALLOC-RECORD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/482) [`ALG-ALLOC-RESCORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/483) |
| `CAP-005` | Opportunities found by patterns, not by lists | v12, v14 | Reduced | Expanded | §59.2, §20 | [`ALG-LAB-DISCOVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/475) [`ALG-ALLOC-RECORD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/482) |
| `CAP-006` | Price of intelligence and when to buy more | v12, v13 | Reduced | Expanded | §62.8 | [`ALG-ALLOC-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/486) |

### Financial records

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-007` | Enterprise ledger and periods | v4, code | Covered | Kept | §27 | [`ALG-LEDGER-BOOKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/432) [`ALG-LEDGER-STREAM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/433) [`ALG-LEDGER-CLOSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/438) |
| `CAP-008` | Treasury, buckets and cash forecast | v13, v4, code | Covered | Expanded | §27, §58.8 | [`ALG-LEDGER-BUCKETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/434) [`ALG-LEDGER-CASH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/439) [`ALG-PLANS-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/607) |
| `CAP-009` | Liquidity and collateral per venue | v12, v13, code | Lost | Restored | §58.8, §59.4 | [`ALG-PLANS-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/607) |
| `CAP-010` | Matching with banks and custodians | v4, code | Covered | Expanded | §27, §58.8 | [`ALG-LEDGER-STATEMENT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/435) [`ALG-EXECUTE-VIEWS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/602) |
| `CAP-011` | Taxes, lots and settlement days | v13, code | Reduced | Expanded | §27, §58.8 | [`ALG-LEDGER-BOOKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/432) [`ALG-EXECUTE-VIEWS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/602) |
| `CAP-012` | Movement of money and custody | v13, ADR 0768 and 0769 | Lost | Changed | §58.7, §58.8 | [`ALG-EFFECT-ABSENCE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/431) [`ALG-EXECUTE-VIEWS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/602) |
| `CAP-013` | Private funds and commitments | v4, code | Covered | Kept | §31 | [`ALG-INVEST-FUNDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/481) |

### Distributed intelligence

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-014` | Three regional nodes that decide alone | v10.1, code | Lost | Restored | §53.1, §53.2 | [`ALG-REGION-EXCHANGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/576) [`ALG-REGION-RETURN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/578) |
| `CAP-015` | Eleven coverage regions, grouped in nodes by evidence | v10.1, ADR 0769 | Lost | Expanded | §53.2, §53.3 | [`ALG-REGION-BRAINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/573) [`ALG-REGION-EXCHANGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/576) |
| `CAP-016` | Local nodes beside a venue | v10.1, v12 | Lost | Restored | §53.4, §62.1, §62.2 | [`ALG-REGION-AGING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/574) [`ALG-REGION-TIME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/577) [`ALG-REFLEX-SPEED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/590) |
| `CAP-017` | Named brains with owners and scores | v12, code | Lost | Expanded | §53.8 | [`ALG-REGION-BRAINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/573) |
| `CAP-018` | Signed envelopes that age and narrow | v12, v15, code | Lost | Restored | §53.5 | [`ALG-REGION-AGING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/574) [`ALG-REGION-TOTAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/575) |
| `CAP-019` | Work through a cut, with fences and return | v10.1, v12, code | Lost | Restored | §53.6 | [`ALG-REGION-RETURN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/578) |
| `CAP-020` | Typed exchange of beliefs between regions | v10.1, v12, code | Lost | Restored | §53.7 | [`ALG-REGION-EXCHANGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/576) |
| `CAP-021` | Joint plans of two regions | v10.1, v12, code | Lost | Restored | §59.6 | [`ALG-PLANS-TWO-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/609) |
| `CAP-022` | Network and time across regions | v10.1, code | Reduced | Expanded | §62.2 | [`ALG-REGION-TIME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/577) |

### Speed

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-023` | Fast never waits for slow | v12, v14 | Lost | Restored | §55.1 | [`ALG-REFLEX-NOWAIT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/588) |
| `CAP-024` | Lanes from microseconds to months | v12, v14, v15 | Lost | Restored | §55.2 | [`ALG-REFLEX-SPEED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/590) [`ALG-REFLEX-PACK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/586) |
| `CAP-025` | Honest limits of physics and nanoseconds | v10.1, v14 | Lost | Expanded | §55.3, §55.4 | [`ALG-REFLEX-SPEED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/590) |
| `CAP-026` | Cognitive compiler: slow thought to fast reflex | v12, code | Lost | Restored | §55.5 | [`ALG-REFLEX-PACK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/586) [`ALG-REFLEX-DISTILL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/587) |
| `CAP-027` | Order books, decoders and gap marks | v10.1, code | Lost | Restored | §55.2, §60.1 | [`ALG-REFLEX-BOOKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/584) |
| `CAP-028` | Forecasts for many horizons at once | v12 | Lost | Restored | §55.6 | [`ALG-TOURNEY-SEAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/579) [`ALG-TOURNEY-SCORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/580) [`ALG-TOURNEY-SPREAD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/582) |
| `CAP-029` | Strategy language with a reason in each rule | v14, code | Lost | Restored | §55.5, §60.3 | [`ALG-REFLEX-PACK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/586) |

### Intelligence

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-030` | Model gateway and cheapest adequate route | v12, v4, code | Covered | Kept | §15 | [`ALG-INQUIRY-GATEWAY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/459) [`ALG-INQUIRY-ONEDOOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/460) |
| `CAP-031` | Competing world models and forecast markets | v12, code | Lost | Restored | §54.3, §54.4 | [`ALG-TOURNEY-SEAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/579) [`ALG-TOURNEY-SCORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/580) [`ALG-TOURNEY-WEIGHT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/581) |
| `CAP-032` | Disagreement is settled by evidence | v12 | Reduced | Expanded | §54.5 | [`ALG-TOURNEY-SPREAD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/582) [`ALG-LAB-CHALLENGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/472) |
| `CAP-033` | Many models only where they pay | v14, v4 | Reduced | Improved | §54.2, §54.6 | [`ALG-TOURNEY-WEIGHT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/581) [`ALG-TOURNEY-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/583) |
| `CAP-034` | Questions by value of information | v12, v4, code | Covered | Kept | §8 | [`ALG-INQUIRY-QUESTIONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/461) [`ALG-EVIDENCE-PACE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/446) |
| `CAP-035` | Beliefs, confidence and contradictions | v12, v4, code | Covered | Kept | §10 | [`ALG-BELIEF-CLAIMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/464) [`ALG-BELIEF-CONFIDENCE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/465) [`ALG-BELIEF-CONFLICT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/468) [`ALG-BELIEF-CAUSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/469) |
| `CAP-036` | Memory of four kinds and a self model | v12, v14, code | Reduced | Improved | §13, §14 | [`ALG-MEMORY-MEMORY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/455) [`ALG-MEMORY-SEARCH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/456) |
| `CAP-037` | Knowledge graph and identity | v12, v4, code | Covered | Kept | §12 | [`ALG-MEMORY-IDENTITY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/453) [`ALG-MEMORY-RELATIONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/454) |
| `CAP-038` | Simulation, digital twins and future trees | v12, v4, code | Reduced | Expanded | §21, §61.6 | [`ALG-LAB-SIMULATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/473) [`ALG-SHELL-PICTURES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/625) |
| `CAP-039` | Agents with contracts, budgets and an end | v12, v4, code | Reduced | Expanded | §57 | [`ALG-LEARN-CONTRACTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/638) [`ALG-LEARN-FAMILIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/639) [`ALG-INQUIRY-TOOLS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/462) |

### Quantum

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-040` | Quantum optimization against classical | v12, v13, code | Reduced | Expanded | §56.3, §56.5 | [`ALG-QUANTUM-PROBLEM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/591) [`ALG-QUANTUM-JUDGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/594) [`ALG-LAB-QUANTUM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/474) |
| `CAP-041` | Quantum machine learning with Google's tools | directive, v13 | Lost | Expanded | §56.2, §56.4 | [`ALG-QUANTUM-IMAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/593) [`ALG-QUANTUM-METHODS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/595) |
| `CAP-042` | Access to Google's quantum hardware | directive, v13 | Lost | Restored | §56.2, §56.8 | [`ALG-QUANTUM-LABEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/592) |
| `CAP-043` | Four labels for kinds of computation | directive, v4 | Reduced | Improved | §56.1, §56.8 | [`ALG-QUANTUM-LABEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/592) |
| `CAP-044` | Quantum never on a fast path | v13, v14, v4 | Covered | Kept | §56.11 | [`ALG-QUANTUM-REMOVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/596) |
| `CAP-045` | Ready for post-quantum cryptography | v13, v4 | Covered | Kept | §33 | [`ALG-PLATFORM-SECRETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/538) |

### Training and learning

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-046` | Training, distillation and a model register | v12, v4, code | Covered | Expanded | §22, §56.5 | [`ALG-EVOLVE-TRAIN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/515) [`ALG-EVOLVE-MODELS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/514) [`ALG-REFLEX-DISTILL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/587) |
| `CAP-047` | Learning from real results | v12, v14, code | Lost | Restored | §56.9, §56.10 | [`ALG-LEARN-OUTCOMES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/635) [`ALG-LEARN-CAUSES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/636) [`ALG-LEARN-LESSONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/637) |
| `CAP-048` | Luck told apart from skill | v14, v4 | Reduced | Improved | §56.9 | [`ALG-LEARN-CAUSES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/636) |
| `CAP-049` | Learning clocks with limits for each speed | v14 | Lost | Restored | §56.9 | [`ALG-LEARN-LESSONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/637) [`ALG-LEARN-MONTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/640) |
| `CAP-050` | Improvement with sealed tests | v4 | Covered | Kept | §22, §42 | [`ALG-EVOLVE-PROMOTE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/506) [`ALG-EVOLVE-ITEMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/510) [`ALG-ASSURE-JUDGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/518) |

### Data

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-051` | Sources with rights, before use | v4, code | Covered | Kept | §11 | [`ALG-EVIDENCE-REGISTER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/440) [`ALG-EVIDENCE-USES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/441) |
| `CAP-052` | Streaming, batch and originals | v10.1, v4, code | Covered | Kept | §12 | [`ALG-EVIDENCE-RAW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/442) [`ALG-EVIDENCE-STREAMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/445) [`ALG-EVIDENCE-CONVERT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/444) |
| `CAP-053` | As it was known then | v10.1, v4, code | Covered | Kept | §13 | [`ALG-MEMORY-HISTORY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/449) [`ALG-MEMORY-ASOF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/450) [`ALG-MEMORY-STUDY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/451) |
| `CAP-054` | Instruments and venues with terms by date | v10.1, code | Lost | Restored | §60.1 | [`ALG-REFLEX-TERMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/585) [`ALG-MARKETS-RECORDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/611) |

### Markets

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-055` | Equities, bonds, currencies, rates, futures, options | v10.1, v12, code | Reduced | Restored | §60.1, §60.2 | [`ALG-MARKETS-RECORDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/611) [`ALG-INVEST-HONEST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/477) [`ALG-MARKETS-DESIGN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/617) |
| `CAP-056` | Real estate, private lending, venture shares and funds | directive, v13 | Reduced | Expanded | §60.1, §60.2 | [`ALG-MARKETS-RECORDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/611) [`ALG-MARKETS-DESIGN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/617) [`ALG-INVEST-HONEST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/477) |
| `CAP-057` | Cryptocurrency and tokenized assets | v10.1, v12, code | Lost | Restored | §60.2, §58.7 | [`ALG-MARKETS-RECORDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/611) [`ALG-EXECUTE-SUITE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/601) |
| `CAP-058` | Prediction and event markets | v12, v13, code | Lost | Restored | §60.4 | [`ALG-MARKETS-EVENTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/612) |
| `CAP-059` | Sports betting, on paper first and by state | v12, directive | Lost | Changed | §60.4, §58.10 | [`ALG-MARKETS-PERSONAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/613) [`ALG-MARKETS-BETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/698) [`ALG-EXECUTE-LAW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/603) |
| `CAP-060` | Commodities, freight and physical goods | v10.1, v12, code | Lost | Restored | §60.6 | [`ALG-MARKETS-LOTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/616) |
| `CAP-061` | Making markets | v12, v13, v15, code | Lost | Restored | §60.3 | [`ALG-REFLEX-QUOTE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/589) |
| `CAP-062` | Creating markets and contracts | v12, v13, code | Lost | Restored | §60.4, §60.7 | [`ALG-MARKETS-DESIGN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/617) |

### Trading and execution

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-063` | Strategy research with every trial counted | v14, v4, code | Covered | Kept | §26 | [`ALG-INVEST-COUNT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/476) [`ALG-INVEST-HONEST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/477) [`ALG-INVEST-RETIRE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/480) |
| `CAP-064` | Paper trading as one environment of seven | v10.1–v15, v4, code | Reduced | Changed | §58.2 | [`ALG-EXECUTE-LABEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/597) [`ALG-INVEST-PAPER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/478) |
| `CAP-065` | Real execution behind five keys, off | ADR 0768 and 0769, v14, v15 | Lost | Changed | §58.3, §58.5 | [`ALG-EXECUTE-KEYS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/598) [`ALG-EXECUTE-JOURNEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/604) [`ALG-EFFECT-ABSENCE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/431) |
| `CAP-066` | Proof ladder from idea to size | v14, code | Reduced | Restored | §58.4 | [`ALG-INVEST-RETIRE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/480) [`ALG-EXECUTE-KEYS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/598) |
| `CAP-067` | Order life with the state unknown | v10.1, code | Lost | Restored | §58.5, §58.9 | [`ALG-EXECUTE-ORDERS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/600) |
| `CAP-068` | One framework for venues, brokers and banks | v10.1, code | Lost | Restored | §58.7 | [`ALG-EXECUTE-SUITE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/601) |
| `CAP-069` | Independent trade record and four views | v10.1, code | Lost | Restored | §58.8 | [`ALG-EXECUTE-VIEWS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/602) |
| `CAP-070` | Legal answer for each activity and place | v10.1, v15, code | Reduced | Expanded | §58.10 | [`ALG-EXECUTE-LAW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/603) |

### Multi-leg

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-071` | Graph of assets, venues, settlement, regions | v12, code | Lost | Restored | §59.1 | [`ALG-PLANS-EDGES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/605) |
| `CAP-072` | Arbitrage and plans of 2 to 20 legs | v10.1, v12, code | Lost | Restored | §59.2, §59.4 | [`ALG-PLANS-VALUE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/606) [`ALG-PLANS-EDGES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/605) |
| `CAP-073` | Value with every way to fail | v12 | Lost | Improved | §59.3, §59.4 | [`ALG-PLANS-VALUE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/606) |
| `CAP-074` | Exit for each partial state | v10.1, v12, code | Lost | Restored | §59.5, §59.7 | [`ALG-PLANS-EXITS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/608) |
| `CAP-075` | Expected against real result, leg by leg | v14 | Lost | Restored | §59.7 | [`ALG-PLANS-COMPARE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/610) |

### Risk

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-076` | Limits before an order exists | v10.1, v4, code | Covered | Kept | §36 | [`ALG-AUTH-LIMITS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/407) |
| `CAP-077` | Independent check in a separate program | v10.1, v15 | Reduced | Expanded | §58.6 | [`ALG-EXECUTE-CHECK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/599) [`ALG-ASSURE-SECOND-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/524) |
| `CAP-078` | Survival of capital first | v12, v14 | Reduced | Restored | §53.5, §58.4 | [`ALG-REGION-TOTAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/575) [`ALG-AUTH-LIMITS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/407) |
| `CAP-079` | Hedging across the whole enterprise | v12, code | Reduced | Restored | §60.5 | [`ALG-MARKETS-EXPOSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/614) [`ALG-MARKETS-HEDGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/615) |
| `CAP-080` | One stop for everything | v10.1, v4, code | Covered | Improved | §36 | [`ALG-AUTH-HALT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/409) [`ALG-AUTH-HALTREAD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/410) [`ALG-AUTH-HALTJOIN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/411) [`ALG-COMMAND-BRAKE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/529) |
| `CAP-081` | Tail events and stress | v12, code | Reduced | Expanded | §60.5, §21 | [`ALG-MARKETS-HEDGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/615) [`ALG-LAB-SIMULATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/473) |

### Companies and creation

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-082` | Buying companies | v14, v4, code | Covered | Kept | §29, §30 | [`ALG-ACQUIRE-EARNINGS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/487) [`ALG-ACQUIRE-STRUCTURE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/488) [`ALG-ACQUIRE-STRESS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/489) [`ALG-ACQUIRE-DEAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/490) [`ALG-ACQUIRE-ROOM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/491) [`ALG-ACQUIRE-PARTIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/492) [`ALG-ACQUIRE-BRIEF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/493) |
| `CAP-083` | Running and selling companies | v4 | Covered | Kept | §30, §32 | [`ALG-OPERATE-WALL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/494) [`ALG-OPERATE-GROUP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/495) [`ALG-OPERATE-IMPROVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/496) [`ALG-OPERATE-SERVICES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/497) [`ALG-OPERATE-GROWTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/498) [`ALG-OPERATE-KEEP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/499) [`ALG-OPERATE-COVENANTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/500) |
| `CAP-084` | Starting businesses and products | v12, v4 | Covered | Kept | §25, §60.7 | [`ALG-VENTURE-STOP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/501) [`ALG-VENTURE-DEMAND-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/502) [`ALG-VENTURE-ECONOMICS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/503) [`ALG-VENTURE-TRANCHE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/504) [`ALG-VENTURE-ROUTES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/505) |
| `CAP-085` | Intellectual property and licensing | v12, v4 | Reduced | Expanded | §25, §60.7 | [`ALG-VENTURE-ROUTES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/505) [`ALG-LEDGER-ENTITIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/437) |
| `CAP-086` | Paid intelligence and mandates for others | v10.1, v13, v15 | Reduced | Changed | §61.9, §58.10 | [`ALG-MOBILE-INVESTOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/633) [`ALG-EXECUTE-LAW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/603) |

### Science

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-087` | Registered experiments and negative results | v4, code | Covered | Kept | §20 | [`ALG-LAB-REGISTER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/470) [`ALG-LAB-ISOLATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/471) |
| `CAP-088` | Cause told apart from coincidence | v12, v4, code | Covered | Kept | §10 | [`ALG-BELIEF-CAUSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/469) |
| `CAP-089` | Scientific discovery and research programs | v12, v4 | Covered | Expanded | §20, §56.10 | [`ALG-LAB-DISCOVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/475) |

### Technology

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-090` | Self-improving engineering with independent review | v4, code, issues | Covered | Kept | §23, §62.7 | [`ALG-EVOLVE-CLASSIFY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/507) [`ALG-EVOLVE-BUILD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/513) [`ALG-EVOLVE-RETURN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/508) |
| `CAP-091` | Technology that looks after itself | v12, directive | Reduced | Expanded | §62.7 | [`ALG-PLATFORM-UPKEEP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/572) |
| `CAP-092` | Event and control fabric | v12, code | Covered | Kept | §6 | [`ALG-PLATFORM-OUTBOX-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/535) [`ALG-PLATFORM-WORKFLOW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/534) [`ALG-PLATFORM-DEADLETTER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/536) |
| `CAP-093` | Languages by need | v10.1, v12, code | Reduced | Changed | §62.3 | [`ALG-QUANTUM-IMAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/593) [`ALG-EVOLVE-RULES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/511) |

### Experience

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-094` | Owner's page with seven questions | v14, v15, v4 | Covered | Kept | §41, §61.4 | [`ALG-COMMAND-HOMEDATA-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/525) [`ALG-COMMAND-HOME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/526) |
| `CAP-095` | One operating environment with windows | directive, v10.1, v12 | Lost | Expanded | §61.2 | [`ALG-SHELL-FRAME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/618) [`ALG-SHELL-SAVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/619) |
| `CAP-096` | 59 applications on shared objects | directive, v10.1, code | Reduced | Expanded | §61.3, §61.4 | [`ALG-SHELL-OBJECTS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/620) [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `CAP-097` | Assistant beside every object | directive, v4 | Reduced | Expanded | §61.5 | [`ALG-SHELL-PANEL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/624) [`ALG-COMMAND-ASK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/527) |
| `CAP-098` | Pictures of world, brains, money and graph | directive, v12, code | Lost | Expanded | §61.6, §61.7 | [`ALG-SHELL-FIGURE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/621) [`ALG-SHELL-PICTURES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/625) |
| `CAP-099` | Five places on the phone and a stop everywhere | v10.1, v4, code | Reduced | Restored | §61.8 | [`ALG-MOBILE-PHONE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/627) [`ALG-MOBILE-STOP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/628) [`ALG-MOBILE-OFFLINE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/630) |
| `CAP-100` | Native apps for Android and iOS | directive, v10.1 | Lost | Changed | §61.8 | [`ALG-MOBILE-CORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/626) [`ALG-MOBILE-NATIVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/634) [`ALG-MOBILE-LOST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/631) |
| `CAP-101` | Notices that arrive in seconds | v10.1, v4 | Reduced | Restored | §61.8 | [`ALG-COMMAND-NOTICES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/530) [`ALG-MOBILE-NOTICES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/629) |
| `CAP-102` | Approval on a separate screen | v4, code | Covered | Kept | §36, §41 | [`ALG-AUTH-APPROVE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/413) [`ALG-AUTH-CONSOLE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/414) |
| `CAP-103` | Public site, rooms and portals | v10.1, v15, code | Lost | Restored | §61.9 | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) [`ALG-MOBILE-INVESTOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/633) |

### Protection and operation

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-104` | Every effect authorized once, with a receipt | v4 | New in version 4 | Kept | §35, §36 | [`ALG-AUTH-WARRANT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/412) [`ALG-EFFECT-CORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/423) [`ALG-EFFECT-GATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/424) [`ALG-EFFECT-RECON-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/426) |
| `CAP-105` | Assurance that is separate from what it checks | v4 | New in version 4 | Kept | §39 | [`ALG-ASSURE-CONTROLS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/516) [`ALG-ASSURE-VAULT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/517) [`ALG-ASSURE-PROBES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/520) [`ALG-ASSURE-SEAL-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/521) [`ALG-ASSURE-ATTEST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/519) |
| `CAP-106` | Zones, doors and secrets | v10.1, v4, code | Covered | Kept | §4, §33 | [`ALG-PLATFORM-LAYOUT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/541) [`ALG-PLATFORM-DOOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/542) [`ALG-PLATFORM-SECRETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/538) [`ALG-PLATFORM-BREAKGLASS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/545) |
| `CAP-107` | Recovery that is rehearsed | v10.1, v4, code | Covered | Kept | §39 | [`ALG-ASSURE-RESTORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/522) [`ALG-PLATFORM-COPIES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/544) |
| `CAP-108` | Succession and emergencies | v4 | New in version 4 | Kept | §39 | [`ALG-AUTH-BUDGET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/415) [`ALG-ASSURE-RESTORE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/522) |
| `CAP-109` | Cost seen and limited | v12, v4, code | Covered | Kept | §40 | [`ALG-ALLOC-COST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/485) |
| `CAP-110` | Observability | v10.1, v4, code | Covered | Kept | §38 | [`ALG-PLATFORM-TRACE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/539) [`ALG-PLATFORM-SILENCE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/540) |

### Expansion and income

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-111` | Engine that expands itself from surprises | v10.1, v12, code | Reduced | Restored | §64.1, §64.3 | [`ALG-EXPAND-TRIGGERS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/646) [`ALG-LAB-DISCOVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/475) |
| `CAP-112` | Open list of ways to earn, 13 in the draft v15 | v15, v13 | Reduced | Expanded | §64.4, §24.2 | [`ALG-EXPAND-WAYS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/647) [`ALG-ALLOC-RECORD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/482) |
| `CAP-113` | Tickets written by the platform itself | directive, code | Lost | Expanded | §64.5 | [`ALG-EXPAND-TICKET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/648) [`ALG-EXPAND-HOLD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/649) |
| `CAP-114` | Mandate signed once instead of a question for each step | v14, v15 | Lost | Expanded | §64.7 | [`ALG-EXPAND-MANDATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/650) |
| `CAP-115` | Growth and stop rules for every line of business | v15 | Reduced | Restored | §64.7 | [`ALG-EXPAND-ROUNDS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/651) [`ALG-VENTURE-TRANCHE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/504) [`ALG-VENTURE-STOP-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/501) |
| `CAP-116` | Freedom earned for one kind of change | v14, v15 | Lost | Restored | §64.7 | [`ALG-EXPAND-EARNED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/652) |
| `CAP-117` | Money stages from nothing to large | v15 | Lost | Restored | §64.4 | [`ALG-ALLOC-ALLOCATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/484) |
| `CAP-118` | Contests, paid tasks, small digital assets and credits | v15 | Lost | Restored | §64.4 | [`ALG-EXPAND-WAYS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/647) [`ALG-ALLOC-RECORD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/482) |
| `CAP-119` | Map of countries, languages and kinds of source | v12, v15 | Lost | Restored | §64.2 | [`ALG-EVIDENCE-PROPOSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/447) [`ALG-EVIDENCE-CONVERT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/444) |
| `CAP-120` | Sources scored by earliness and use | v12, v15 | Reduced | Restored | §64.2 | [`ALG-EVIDENCE-PROPOSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/447) |
| `CAP-121` | Reason of each edge, and its two tests | v14, v15 | Reduced | Restored | §64.9 | [`ALG-INVEST-COUNT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/476) [`ALG-INVEST-RETIRE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/480) |
| `CAP-122` | Calendar of forced flows | v12, v15 | Lost | Restored | §64.9 | [`ALG-INVEST-HONEST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/477) |
| `CAP-123` | Race against last quarter and days without rented models | v14, v15 | Lost | Restored | §64.8 | [`ALG-EVOLVE-CAPS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/509) [`ALG-EVOLVE-MODELS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/514) |
| `CAP-124` | Roads not taken and memory of actions | v12, v15 | Reduced | Restored | §64.8 | [`ALG-LEARN-OUTCOMES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/635) [`ALG-LEARN-CAUSES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/636) |
| `CAP-125` | Who moves first between regions and markets | v10.1, v12 | Reduced | Restored | §64.8 | [`ALG-REGION-EXCHANGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/576) |
| `CAP-126` | Specialists for one event | v12 | Lost | Restored | §64.3 | [`ALG-TOURNEY-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/583) |
| `CAP-127` | Household, seller's absence and day one in a purchase | v14, v15 | Lost | Restored | §64.9 | [`ALG-ACQUIRE-STRESS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/489) [`ALG-ACQUIRE-ROOM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/491) [`ALG-ACQUIRE-BRIEF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/493) |
| `CAP-128` | Comparison with a simpler life | v14 | Lost | Restored | §64.9 | [`ALG-ALLOC-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/486) |
| `CAP-129` | One global wallet that supplies every exchange from one source | code, directive | Reduced | Restored | §27.13 | [`ALG-LEDGER-WALLET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/655) [`ALG-LEDGER-SUPPLY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/656) [`ALG-LEDGER-TIMING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/660) |
| `CAP-130` | Company board: every department sees earnings, needs and spare means | directive | Reduced | Expanded | §65.1, §65.2 | [`ALG-ALLOC-BOARD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/672) |
| `CAP-131` | Earmarks: profit divided by one fixed order | directive | Lost | Expanded | §65.3 | [`ALG-ALLOC-EARMARK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/673) |
| `CAP-132` | Our own marketing and sales | directive | Lost | Expanded | §65.4 | [`ALG-VENTURE-MARKETING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/680) [`ALG-VENTURE-SALES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/681) |
| `CAP-133` | Kept rules: trading and betting rules | archive | Reduced | Restored | §66.2 | [`ALG-EXECUTE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/692) [`ALG-INVEST-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/670) [`ALG-MARKETS-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/699) [`ALG-PLANS-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/697) [`ALG-REGION-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/688) |
| `CAP-134` | Kept rules: risk rules | archive | Reduced | Restored | §66.3 | [`ALG-AUTH-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/658) [`ALG-EXECUTE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/692) [`ALG-INVEST-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/670) [`ALG-LEDGER-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/661) [`ALG-MARKETS-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/699) [`ALG-REGION-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/688) |
| `CAP-135` | Kept rules: money and cost rules | archive | Reduced | Restored | §66.4 | [`ALG-ALLOC-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/674) [`ALG-AUTH-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/658) [`ALG-INVEST-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/670) [`ALG-LEDGER-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/661) [`ALG-REGION-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/688) [`ALG-TOURNEY-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/689) [`ALG-VENTURE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/682) |
| `CAP-136` | Kept rules: company buying rules | archive | Reduced | Restored | §66.5 | [`ALG-ACQUIRE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/676) [`ALG-INVEST-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/670) |
| `CAP-137` | Kept rules: company running and selling rules | archive | Reduced | Restored | §66.6 | [`ALG-OPERATE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/678) |
| `CAP-138` | Kept rules: selling rules | archive | Reduced | Restored | §66.7 | [`ALG-VENTURE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/682) |
| `CAP-139` | Kept rules: learning and science rules | archive | Reduced | Restored | §66.8 | [`ALG-ASSURE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/684) [`ALG-BELIEF-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/667) [`ALG-EVOLVE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/683) [`ALG-INQUIRY-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/666) [`ALG-INVEST-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/670) [`ALG-LAB-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/669) [`ALG-LEARN-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/702) [`ALG-MEMORY-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/665) [`ALG-QUANTUM-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/691) [`ALG-TOURNEY-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/689) |
| `CAP-140` | Kept rules: source rules | archive | Reduced | Restored | §66.9 | [`ALG-EVIDENCE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/663) |
| `CAP-141` | Kept rules: rules for running and repairing itself | archive | Reduced | Restored | §66.10 | [`ALG-ASSURE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/684) [`ALG-AUTH-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/658) [`ALG-COMMAND-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/685) [`ALG-EFFECT-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/659) [`ALG-EVOLVE-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/683) [`ALG-PLATFORM-KEPT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/686) |

### Money around the world

| ID | Capability | From | In version 4 | Now | Blueprint | Work |
|---|---|---|---|---|---|---|
| `CAP-142` | Cheapest road for money, compared by whole cost | owner 2 January 2027, code | New in version 4 | New | §67.5 | [`ALG-TREASURY-ROADS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1138) [`ALG-TREASURY-FINDER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1142) [`ALG-TREASURY-AVOID-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1141) |
| `CAP-143` | Every currency and region by dated facts | owner 2 January 2027 | New in version 4 | New | §67.3 | [`ALG-TREASURY-CURRENCY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1139) [`ALG-TREASURY-LOOKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1140) |
| `CAP-144` | Any new bank, wallet or exchange in ten steps | owner 2 January 2027, code | New in version 4 | New | §67.6 | [`ALG-TREASURY-PLACES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1144) [`ALG-TREASURY-TYPES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1145) [`ALG-TREASURY-PLATFORMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1146) |
| `CAP-145` | One number for each movement | owner 2 January 2027, code | New in version 4 | New | §67.9 | [`ALG-TREASURY-MOVES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1149) [`ALG-TREASURY-VIEWS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1150) |
| `CAP-146` | Borrowing as one more road | owner 2 January 2027 | New in version 4 | New | §67.8 | [`ALG-TREASURY-OFFERS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1152) [`ALG-TREASURY-QUESTIONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1153) [`ALG-TREASURY-CALLS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1154) [`ALG-TREASURY-LADDER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1155) |
| `CAP-147` | Money that flows all day through wallets, exchanges and multi-asset banks | owner 2 January 2027 | New in version 4 | New | §68.1, §68.3 | [`ALG-TREASURY-NETWORK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1162) [`ALG-TREASURY-ENGINE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1164) [`ALG-TREASURY-WORTH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1163) [`ALG-TREASURY-FLOWDAY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1165) |
| `CAP-148` | One signed flow mandate with a second guard in the wallet | owner 2 January 2027 | New in version 4 | New | §68.4, §68.5 | [`ALG-TREASURY-MANDATE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1161) [`ALG-TREASURY-RULES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1169) [`ALG-TREASURY-BREAKS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1170) |
| `CAP-149` | Decentralized exchanges and chains by strict rules | owner 2 January 2027, code | New in version 4 | New | §68.6 | [`ALG-TREASURY-POOLS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1168) [`ALG-TREASURY-CHAINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1166) [`ALG-TREASURY-COINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1167) |
| `CAP-150` | Capital Manager: one service that knows each strategy and manages money to the second | owner 2 January 2027 | New in version 4 | New | §69.1, §69.4 | [`ALG-TREASURY-ASK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1173) [`ALG-TREASURY-SIZE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1174) [`ALG-TREASURY-GIVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1175) [`ALG-TREASURY-SPREAD-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1176) [`ALG-TREASURY-CLOCK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1177) [`ALG-TREASURY-CAPDAY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1183) |
| `CAP-151` | Risk tolerance chosen by the owner, with sizes that grow with earned money | owner 2 January 2027 | New in version 4 | New | §69.7 | [`ALG-TREASURY-SETTING-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1178) [`ALG-TREASURY-GROW-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1179) |
| `CAP-152` | Lowest cost and lowest lawful tax in each money decision | owner 2 January 2027 | New in version 4 | New | §69.8 | [`ALG-TREASURY-TAXES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1180) [`ALG-TREASURY-REMAINS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1181) |
| `CAP-153` | A money manager that always learns | owner 2 January 2027 | New in version 4 | New | §69.9 | [`ALG-TREASURY-LESSONS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1182) [`ALG-TREASURY-WHYPAGE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1184) |
| `CAP-154` | Fast chains of chances across markets, from coins to bets to collectibles | owner 2 January 2027 | New in version 4 | New | §69.12 | [`ALG-TREASURY-PURSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1185) [`ALG-TREASURY-CHAIN-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1186) [`ALG-TREASURY-RARE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1187) |
| `CAP-155` | A share of profit that is banked and never invested again | owner 2 January 2027 | New in version 4 | New | §69.13, §65.3 | [`ALG-TREASURY-BANKED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1188) |
| `CAP-156` | One Capital Manager for every kind of asset and market | owner 2 January 2027 | New in version 4 | New | §69.15, §67.6 | [`ALG-TREASURY-EVERY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1189) |
| `CAP-157` | The service strategy of the Capital Manager: nine parts, one always-on home, six building steps | owner 2 January 2027 | New in version 4 | New | §70.1, §70.8 | [`ALG-TREASURY-PICTURE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1190) [`ALG-TREASURY-SOLVER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1191) [`ALG-TREASURY-LEADER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1192) [`ALG-TREASURY-PATTERNS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1193) [`ALG-TREASURY-REGRET-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1194) |
| `CAP-158` | How money moves, what we build and connect to: eight ways, one plug, seventeen kinds of connection | owner 2 January 2027 | New in version 4 | New | §71.2, §71.4 | [`ALG-TREASURY-PLUG-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1195) [`ALG-TREASURY-INVENTED-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1196) [`ALG-TREASURY-ARRIVALS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1197) [`ALG-TREASURY-CONNECT-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1198) [`ALG-TREASURY-MOVEPROOF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1199) |
| `CAP-159` | The named banks and services, a first choice and a spare for each job, with price and open questions | owner 2 January 2027 | New in version 4 | New | §72.1, §72.2 | [`ALG-TREASURY-SHEETS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1200) [`ALG-TREASURY-OWNPURSE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1201) |
| `CAP-160` | Every exchange of the world in one book, with gateways, eight families of connector and a maker that adds more | owner 2 January 2027 | New in version 4 | New | §73.2, §73.5 | [`ALG-TREASURY-VENUEBOOK-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1202) [`ALG-TREASURY-FAMILY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1203) [`ALG-TREASURY-MAKER-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1206) [`ALG-TREASURY-SAMEITEM-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1207) [`ALG-TREASURY-WATCH-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1208) [`ALG-TREASURY-ORDERHALF-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1204) [`ALG-TREASURY-LIBBOX-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/1205) |

491 tasks and 16 components are not named above. They support several capabilities at once, for example record formats and stores. Each is tied to a feature in [`traceability.yaml`](traceability.yaml).

## Contradictions between versions, and how they are settled

| Question | Earlier answers | Now | Decision in the blueprint |
|---|---|---|---|
| Is paper trading the product? | v4: investing stays on paper. ADR 0769: no | It is one of seven environments | `DEC-55` |
| Real execution | ADR 0768: four doors and five locks. v14, v15: proof ladder and envelope. v4: not designed | Designed with five keys for each activity. Off. Refused by the code until `OD-LIVE` is answered, a new decision record replaces ADR 0003, and the connection has its own specification | `DEC-56` |
| One brain or many? | v10.1, v12: regional. v14: regions later. v4: one center | Three layers in the design. One process may carry all regions while the profile is small | `DEC-57` |
| How many brains? | v12: 18 and more. v14: eight engines | 46 responsibilities on shared mechanisms, not 46 services | `DEC-58` |
| How many legs? | v10.1: 8 paths. v12: 2 to 20 | 2 to 20, chosen by expected value | `DEC-62` |
| Are steps at two venues one step? | Some texts spoke of atomic cycles | Never assumed. Each half-finished state has a way out | `DEC-61` |
| Racing the fastest firms | v10.1, v14: out of scope | Speed is measured first. Nothing promises nanoseconds | `DEC-60`, `DEC-68` |
| Phone: web page or app? | v10.1 and v4: installed web page | Native apps in the design, web page first. `OD-MOBILE` | `DEC-65` |
| Web technology | v10.1: one Leptos code base. Code: Next.js and a second server console | Next.js stays; the second console ends after its pages exist in the portal | `DEC-66` |
| Languages | Rust everywhere (rule in force) | Rust, with Python only in the laboratory. `OD-LANGS` | `DEC-69` |
| Quantum | v4: a laboratory bench. Directive: one with the AI | Same life cycle as every model, never on a fast path, labelled | `DEC-63` |
| Learning from profit | v12, v14: yes, in several clocks. v4: hardly | Lessons are candidates that pass the same gate | `DEC-71` |
| Sports wagering | v12: included | Closed, opened by state after a legal answer | `DEC-72` |
| Mandates for others | v10.1, v13: portal and fees | Designed, closed until the law is clear. `OD-ACTIVITIES` | `DEC-67` |
| A daily profit goal | In the code | Not a goal of the blueprint. `OD-DIRECTION` | §7.2 |

### Two proposed decisions that change a rule in force

There is no active register of decision records (`OD-ADR`), so they are written here as **proposals**. Neither has any effect until the owner decides.

1. **Real execution may exist, switched off** (`OD-LIVE`). *Today*: ADR 0003 and three layers in the code refuse every live order. *Proposal*: one activity at a time may be activated with five keys, each signed by a different identity. In a one-person profile the owner still influences two of them, and §58.3 says so. *Before that*: every control of `ALG-EXECUTE` proven on simulated venues, a legal answer, a loss limit, and a specification for the one connection wanted. *If refused*: nothing else in the plan changes.
2. **Native phone apps** (`OD-MOBILE`). *Today*: the phone is an installed web page. *Proposal*: Android and iOS apps on a shared core. *Cost*: two languages, two store accounts, more upkeep. *If refused*: the web page keeps every function except widgets and keys held by the hardware.

## Every page that exists today

75 pages of the portal were looked at by address and purpose: 11 stay, 30 move into an application, 34 join another page. None is deleted now. An old address leads to the new one, and a page ends only when its replacement shows the same facts.

| Page today | What happens | New place | Why or what changes | Work |
|---|---|---|---|---|
| `(portal)/` | Keep | Executive Home `AP-01` | Becomes the executive home | [`ALG-COMMAND-HOME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/526) |
| `(portal)/admin/access` | Move and improve | Administration `AP-57` | People and rights | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/admin/autonomy` | Move and improve | Administration `AP-57` | Keeps its refusal of live levels | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/agents` | Move and improve | Autonomous Agents `AP-37` | Gains contracts and budgets | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/capital` | Join | Capital Management `AP-07` | One place for allocation | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/capital/exploration` | Join | Capital Management `AP-07` | View of the same application | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/cognition/precedents` | Move and improve | Evidence and Decisions `AP-48` | Earlier cases beside each decision | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/cognition/self-model` | Join | Model Management `AP-38` | Trust of models and brains | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/command/alerts` | Join | Executive Home `AP-01` | One list of what needs a person | [`ALG-COMMAND-NOTICES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/530) |
| `(portal)/command/regions` | Move and improve | Distributed Brains `AP-36` | Regional brains with their limits and age | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/compliance` | Move and improve | Audit History `AP-56` | Reads the audit record | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/data-sources` | Move and improve | Data Sources `AP-46` | Sources with rights and terms | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/data-sources/health` | Join | Data Sources `AP-46` | View of the same application | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/data-sources/registrations` | Join | Data Sources `AP-46` | View of the same application | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/execution/arbitrage` | Move and improve | Arbitrage `AP-19` | Gains plans and their exits | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/execution/fills` | Join | Orders `AP-17` | Part of the detail of an order | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/execution/venues` | Move and improve | Positions `AP-18` | Venue view of positions | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/execution/withdrawals` | Join | Banking `AP-05` | Proposals only; no control moves money | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/integrations` | Move and improve | Technology Operations `AP-50` | Connections and their state | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/intelligence/analytics` | Join | AI Intelligence `AP-35` | View of the same application | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/intelligence/correlation` | Join | Risk `AP-25` | Dependence belongs to risk | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/intelligence/decisions` | Move and improve | Evidence and Decisions `AP-48` | Decisions with their evidence | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/intelligence/explanations` | Join | Evidence and Decisions `AP-48` | Part of each decision | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/intelligence/news` | Move and improve | Global Markets `AP-13` | Beside the market it concerns | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/intelligence/predictions` | Move and improve | AI Intelligence `AP-35` | Forecasts with their scores | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/intelligence/regimes` | Join | Economic Intelligence `AP-26` | State of the economy and markets | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/loop` | Move and improve | Technology Operations `AP-50` | The cycle as a technical view | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/loop/dataflow` | Join | Technology Operations `AP-50` | View of the same application | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/markets` | Move and improve | Global Markets `AP-13` | World, sessions, instruments | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/models` | Move and improve | Model Management `AP-38` | Gains versions and rivals | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/offline` | Keep | Same place | Shown by the shell without a connection | [`ALG-MOBILE-OFFLINE-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/630) |
| `(portal)/operations/mesh` | Join | Distributed Brains `AP-36` | Links between regions | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/operations/telemetry` | Move and improve | System Health `AP-51` | State of the system | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/orders` | Move and improve | Orders `AP-17` | Simulated orders; no button sends one | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/policy/status` | Move and improve | Administration `AP-57` | Rules in force | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/portfolio` | Move and improve | Portfolio Management `AP-11` | Holdings and reasons | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/portfolio/pnl` | Join | Portfolio Management `AP-11` | View of the same application | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/portfolio/positions` | Move and improve | Positions `AP-18` | Positions and settlement | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/research/backtesting` | Move and improve | Research `AP-42` | Results with the count of trials | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/research/quantum` | Move and improve | Quantum Experiments `AP-41` | Gains the four labels | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/risk` | Move and improve | Risk `AP-25` | Risk of the whole enterprise | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/risk/audit` | Join | Audit History `AP-56` | One audit history | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/risk/limits` | Join | Risk `AP-25` | View of the same application | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/risk/recalibrations` | Join | Risk `AP-25` | View of the same application | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/signals` | Join | Opportunities `AP-24` | A signal is an early opportunity | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/strategies` | Move and improve | Trading `AP-16` | Gains the ladder of proof | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/system` | Join | System Health `AP-51` | One state of the system | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/topology` | Move and improve | Infrastructure `AP-49` | Becomes the map of the enterprise | [`ALG-SHELL-SUITES-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/623) |
| `(portal)/treasury/accounts` | Move and improve | Accounts `AP-04` | Accounts and differences | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/treasury/corridors` | Join | Treasury `AP-06` | View of the same application | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/treasury/ledger` | Move and improve | Financial Statements `AP-09` | Books and periods | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/treasury/mandates` | Move and improve | Treasury `AP-06` | What treasury may do | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/treasury/products` | Join | Treasury `AP-06` | Safe places for waiting money | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/treasury/transfer-gate` | Move and improve | Approvals `AP-55` | Refused and waiting movements | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(portal)/treasury/wallet` | Join | Accounts `AP-04` | One list of accounts and wallets | [`ALG-SHELL-MONEY-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/622) |
| `(auth)/access-denied` | Keep | Same place | Entrance | [`ALG-SHELL-FRAME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/618) |
| `(auth)/account-locked` | Keep | Same place | Entrance | [`ALG-SHELL-FRAME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/618) |
| `(auth)/agreements` | Keep | Same place | Entrance; text needs counsel | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(auth)/forgot-password` | Keep | Same place | Entrance; ends when passkeys are the only way in | [`ALG-MOBILE-LOST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/631) |
| `(auth)/reset-password` | Keep | Same place | Entrance; ends with the page above | [`ALG-MOBILE-LOST-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/631) |
| `(auth)/session-expired` | Keep | Same place | Entrance | [`ALG-SHELL-FRAME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/618) |
| `(auth)/sign-in` | Keep | Same place | Entrance | [`ALG-SHELL-FRAME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/618) |
| `(auth)/sign-up` | Keep | Same place | Stays closed to the public | [`ALG-MOBILE-INVESTOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/633) |
| `(auth)/verify-email` | Keep | Same place | Entrance | [`ALG-SHELL-FRAME-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/618) |
| `(marketing)/company` | Join | Public site | One public site of its own | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(marketing)/contact` | Join | Public site | One public site of its own | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(marketing)/developers` | Join | Public site | One public site of its own | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(marketing)/institutional` | Join | Public site | May promise nothing that is not open | [`ALG-MOBILE-INVESTOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/633) |
| `(marketing)/legal/privacy` | Join | Public site | Text needs counsel | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(marketing)/legal/risk-disclosures` | Join | Public site | Text needs counsel | [`ALG-MOBILE-INVESTOR-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/633) |
| `(marketing)/legal/terms` | Join | Public site | Text needs counsel | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(marketing)/platform` | Join | Public site | One public site of its own | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(marketing)/security` | Join | Public site | One public site of its own | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(marketing)/technology` | Join | Public site | One public site of its own | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |
| `(marketing)/welcome` | Join | Public site | Same purpose as the landing page | [`ALG-MOBILE-ROOMS-01`](https://github.com/droderiquesit/quantum-ai-platform/issues/632) |

**Outside the portal**

| Part | What happens | Why |
|---|---|---|
| `frontend/landing` | Becomes the one public site; the portal's public pages join it | Two sites with the same pages drift apart |
| `backend/crates/apps/qip-web`, eight pages: agents, audit, execution, governance, opportunities, portfolio, risk, theses | Ends after the matching applications exist | A second console shows a second truth |
| `frontend/mobile` | Keeps its web page; gains the shared core | `OD-MOBILE` decides on native apps |

59 applications are designed. 29 take over pages that exist. The others start empty and say so until their records exist.

## The design deliverables for the interface

| Asked for | Where |
|---|---|
| Information architecture, navigation | §61.3 |
| Applications and screens: 59 and 232 | §61.4 |
| Desktop and tablet wireframe, five saved workspace layouts | §61.2 |
| Phone wireframe with three screens, navigation | §61.8 |
| User journeys | §61.10, §63.11 to §63.13 |
| Interaction, components, type, color, charts, states, motion, performance | §61.11 |
| Accessibility and responsive behavior | §61.11, `specs/025-financial-operating-system`, `specs/026-mobile-and-portals` |
| Live refresh, loading, error and offline states | §61.11, §61.8 |
| Notices | §61.8 |
| Permissions on desktop and phone | §61.12 |
| Public site, investor, partner, company, reporting and administration portals | §61.9 |

These are wireframes and rules, not finished screens. Nobody has tried them yet.


## What this comparison could not do

- **The archive was read a third time, file by file, and is closed to agents again.** The first two readings used keywords and about 90 full files. The third read every note, and the parts of machine-made records that can hold an idea; evidence lists, test results and added code were sorted by program. `ARCHIVE.md` shows the state of every file, and the recovered rules stand in chapter 66 of the blueprint.
- Old version numbers describe designs. Whether each was ever fully built is answered by the audit of the code, not by this table.
- The pages were sorted by address, title and code, not by watching people use them.
