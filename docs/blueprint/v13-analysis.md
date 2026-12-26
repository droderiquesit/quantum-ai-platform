# Blueprint v12.0 analysis and the v13.0 update

Date: 2026-12-23. This analysis reads Master Blueprint v12.0
(`source/algorik-master-blueprint-v12.0.txt`), GCP Full Platform Blueprint
v3.0, the requirement register (`requirements/R12-*.json`) and the tree, against
the owner directive: make the blueprint a fully featured financial
money-making system, add worldwide data scraping ingestion, and use quantum and
the latest AI.

## 1. What v12.0 does well

- **Decision architecture.** Eight stages, two brains, a federated cognitive
  core, regional reflex cells, a deterministic Risk Gate and one authoritative
  double-entry ledger. The safety and correctness boundary is explicit (§1.2,
  §1.3): AI proposes; deterministic controls dispose.
- **Data and evidence discipline.** §6 Scout Fabric and §7 Evidence fabric
  already say the right things: no fixed source list, source scoring, no
  single source is truth, provenance, pass-through rather than warehousing
  external content.
- **Breadth of financial scope.** §12 Asset, §13 Capital, §14 Risk, §15
  Ledger, §16–17 Reflex and arbitrage, §18 Execution and market making, §19
  prediction markets, §20 commerce, §21 asset coverage, §10 Model Foundry,
  §11 Quantum Foundry, §23 Intelligence Expansion.
- **Register and honesty.** 1,518 requirements are traced to pages and scored
  from code. The platform is paper-trading only and says so in every layer.

## 2. Gaps against the directive

| # | Gap in v12.0 | Evidence in v12.0 | What v13.0 adds |
|---|---|---|---|
| G1 | No explicit profit engine. It lists ways to act, not which books make money, net of every cost, or when a book is killed for losing. | §12, §13, §18–§20 name capabilities; no net-profit, unit-economics, cost-to-edge or kill-budget requirement exists. `CLAUDE.md` says beating a benchmark is not a goal. | §34: profit centres as books; net profit after all costs; cost-to-edge accounting; strategy-to-profit pipeline; kill rules; compounding; measured metrics. |
| G2 | Worldwide scraping is a source universe, not a runtime. No coverage matrix, crawler fleet, per-jurisdiction fetch rule, multilingual pipeline, freshness class or crawl budget. | §6.1 lists source classes; §6.2–6.3 are a six-step loop. R12-DATA rows cover admission, scoring and legality checks; none defines a worldwide crawler runtime. | §35: coverage matrix (regions, 60+ languages, nine source classes), isolated crawler fleet, lawful fetch decision before every fetch, multilingual extraction, corroboration, poisoning defence, freshness/cost SLOs, takedown. |
| G3 | Frontier AI is allowed but not governed as a moving target. | §10.1 permits large models in the slow lane; no admission gate, role permit, provider-neutral gateway, grounding rule or red-team cadence per model version. | §37: model registry per role, provider-neutral gateway with budgets and failover, agentic tool controls, retrieval grounding, distillation to reflex, independent evaluation. |
| G4 | Quantum has no path from simulator to measured value. | §11 has a foundry and router; no provider qualification, benchmark protocol that prices job cost/latency, eligible workload portfolio or post-quantum cryptography. Current tree: simulator only. | §36: current-state honesty, workload portfolio with classical checks, qualification and benchmark protocol, async costed jobs, QML experiments, post-quantum cryptography. |
| G5 | No profit-centre accountability. | §15 ledger and §22 attribution are exact; no requirement ties a profit centre to its own subledger, grant, limit, cost statement and kill rule. | §34.2, §34.4–§34.5, §38 I7–I10. |

## 3. What v13.0 is, and is not

v13.0 is an additive Markdown edition stored at
`source/algorik-master-blueprint-v13.0.md`, hash-recorded in `README.md`. It
carries v12.0 (§1–§33) and GCP v3.0 by reference, deletes no section, and adds
§34–§41. On the same day the edition was extended in place with two addenda,
placed after §41 so that earlier numbering and citations stay stable:

- **§42 Release Readiness and Operational Assurance** adds the ready-to-release
evidence bundle, release gates, service-level objectives, runbooks, game days,
backup and restore, security and privacy assurance, training-corpus rights,
and profit-centre close with jurisdictional tax. Its 13 requirements are
`R13-<DOMAIN>-11042` to `R13-<DOMAIN>-11054`.
- **§43 Daily Profit Mandate** makes the platform's one purpose explicit: make
lawful net-positive paper profit every day, and find a way when the obvious
one is not there. It adds the daily clock and close, the daily hunt across the
eight profit centres, the daily exploration quota, flat-day and miss review,
daily loss budgets, and daily conduct and report limits. Its 12 requirements
are `R13-CAPITAL-11055` to `R13-COVERAGE-11066`.

Both addenda keep the paper-trading boundary unchanged: the target is paper
profit, live capital stays `BLOCKED`, and a target never overrides the Risk
Gate, the ledger or the kill switch.

The register slice `requirements/R13-M1.json` decomposes the new sections
(§34–§43) into 66 requirements cited as `v13.0 §…`; `assessment/R13-M1.json`
scores each from the tree. Views are rendered by `qip blueprint render`.

v13.0 does **not** enable live trading or real money movement. The owner's
directive asks for a money-making system; the blueprint defines the full
system and marks every requirement that needs live orders, real money movement
or external action with `LIVE_CAPITAL` or `EXTERNAL_ACTION`. Those rows are
`BLOCKED` (ADR 0003, ADR 0021, ADR 0099 conflict C1, owner decision 33). The
three paper-trading enforcement layers are untouched.

## 4. Current-state facts behind the assessment

These facts set the v13.0 assessment and come from the working agreement and
the existing register:

- **Quantum:** QAOA runs on `SimulatedProvider`; classical baseline computed
  every time; `HostedProvider` seam has no production caller; no Qiskit code
  and no hardware job submission in the tree. `R12-QUANT-10208` is `PARTIAL`.
- **Scraping/ingestion:** pass-through raw discard is `COMPLETE`
  (`R12-DATA-1029`); untrusted fetched content handling is `DEPLOY-READY`
  (`R12-SEC-9065`); Scout discovery, scoring, legality and lifecycle are
  `PARTIAL`; adapter generation is `MISSING` (`R12-DATA-1104`). There is no
  worldwide crawler fleet, no UN-wide coverage matrix, no multilingual
  extraction pipeline and no 60-language claim in code.
- **Frontier AI:** language models are slow-lane only; the fast brain refuses
  to start with a model-calling agent; a language model cannot emit a decision
  number. There is no multi-provider model gateway, no per-model red-team
  registry and no frontier-to-reflex distillation pipeline as specified here.
- **Profit accounting:** exact attribution and ledger postings exist; there is
  no profit-centre subledger with cost-to-edge accounting, no net-profit
  promotion gate and no deterministic strategy loss-budget kill beyond the
  existing risk limits.

New rows are therefore scored `MISSING` (not built), `PARTIAL` where an
existing partial capability is extended, or `BLOCKED` where live capital or
external action is required. One row is `COMPLETE`: `R13-ARCH-11038`, because
the roadmap now carries Phases 11 to 13. No other new row claims `COMPLETE`.

> Update, 2026-12-23: the register has since been re-assessed after the v13.0 build. 63 of the 66 R13-M1 rows are `COMPLETE`; the three live-capital or external-action rows `R13-GOV-11008`, `R13-COMMERCE-11009` and `R13-EXEC-11010` remain `BLOCKED`. The assessment in `assessment/R13-M1.json` and the rendered traceability matrix are the authority; this analysis records the state before the build.

## 5. Reading order

1. [`../README.md`](../README.md) — the map of all documentation.
2. `source/algorik-master-blueprint-v13.0.md` — the added sections §34–§43.
3. `README.md` — sources, hashes and precedence.
4. `requirements.md` and `traceability-matrix.md` — rendered from the JSON
   register, including the `R13-` rows.
5. `assessment/R13-M1.json` — why each new row has its status.
