# 15 — Data Discovery

How an information need becomes a judged candidate source: the first twelve of
the brief's eighteen steps. The last six, and every purchase, are in
[16](16-Data-Procurement.md). What the platform wants to know is in
[14](14-Global-Data-Intelligence.md); the value arithmetic is in
[22](22-Value-of-Information.md); the rules on licences and personal data are
in [24](24-Data-Governance.md).

## 1. Verdict

- **The repository judges candidates it is given and, by decision, finds
  none.** ADR 0157 says "No discovery path. The platform will not find a
  useful publisher by itself", and ADR 0180 decision 3 and ADR 0184 kept that.
  The discovery cadence is off in every environment and the committed
  candidate list holds 8 entries, 7 of them placeholders [V].
- **Discovery here is requirement-led.** A decision names what it needs; the
  platform looks at what it already holds; candidates are proposed for a
  person; a person reads the terms. Class `IMPROVE` for `svc.data.catalog`,
  `ADD` for the requirement record in `svc.data.procure`. Priority `P1`.
- **`KEEP` the judging machinery unchanged**: three-valued legality where
  "Unknown is not permitted", legality before any score, probe evidence
  before a source exists, the personal-data screen, and registration that
  needs a named operator.
- **Legality runs before sampling.** The brief lists reliability (step 7)
  before permitted usage and licensing (steps 8 and 9). The names are kept;
  the order of execution puts 8 and 9 first, because fetching a sample from a
  source whose terms are unread is already collection (`BP4-D10`).
- **Do not build**: a crawl or search stage that adds candidates unreviewed;
  automated registration (the code's own constant reads "anonymous or
  automated registration is not a path this platform offers"); a weighted
  score that could outvote a licence.

## 2. What exists today

All paths are under `backend/crates/` unless they start elsewhere.

| Thing | Path | State | Note |
|---|---|---|---|
| Finder lifecycle | `services/qip-data-finder/src/finder.rs`, `decision.rs` | IMPLEMENTED, TESTED | Twelve stages declared. `Sandbox` and `Promote` are "recorded by nothing in `src/`"; `tests/sandbox_lifecycle.rs` pins that gap |
| Legality | `services/qip-data-finder/src/legal.rs` | IMPLEMENTED, TESTED | Permitted, Forbidden, Unknown; combined by the least permissive |
| Scoring and routing | `services/qip-data-finder/src/scoring.rs` | IMPLEMENTED, TESTED | Weights: reliability 0.30, freshness 0.20, uniqueness 0.20, historical value 0.15, cost efficiency 0.15 [V]. "Legality is not a score" |
| Probe evidence | `services/qip-data-finder/src/probe.rs`, `source.rs` | IMPLEMENTED, TESTED | A source cannot be built without evidence; the network probe reports Unavailable, because the crate opens no sockets |
| Registration and personal-data screen | `services/qip-data-finder/src/registration.rs`, `personal_data.rs` | IMPLEMENTED, TESTED | A named operator; a source carrying personal data on natural persons is not registered |
| Uniqueness against incumbents | `services/qip-data-finder/src/source_alpha.rs` | IMPLEMENTED, TESTED | Gain is one minus R-squared over all incumbents; at least 8 observations [V] |
| Candidate catalogue | `services/qip-data-finder/src/catalogue.rs`, `data/datasets/source-candidates.json` | IMPLEMENTED | 1 `declared`, 7 `undetermined` [V]; an entry with no egress route is refused at load |
| Discovery desk | `apps/qip-deepbrain/src/discovery.rs` | IMPLEMENTED, TESTED; switched off | A cadence over an operator's list. It "does **not** build the CRAWL stage" |
| Adapter proposal tool | `apps/qip-cli/src/adapter_proposals.rs` (ADR 0184) | IMPLEMENTED, TESTED | "A proposal, never an adapter": it prints, and writes nothing |
| Value-ranked gaps and information requests | `services/qip-ingest-fabric/src/coverage.rs`, `apps/qip-deepbrain/src/research.rs` | IMPLEMENTED, TESTED | For trading theses only. ADR 0712 decides a two-world expected value and leaves the payoff "unpriced, never as zero" |
| Licence record with quoted terms | ADR 0157 decisions 1 to 3 | DOCUMENTED | The fields it names (`read_by`, `spend_approval`, the `Unrecorded` state) do not appear in the crate [V] |
| The governed scraper | `scripts/scraper/` | IMPLEMENTED | An operator's tool that reads given addresses and writes proposals. Its README says "It is not part of the platform" and that no live page has been fetched |

## 3. Design

### 3.1 The path

```mermaid
flowchart TD
    S1["1. Define the information requirement"] --> S2["2. Determine its potential value"]
    S2 -->|"below the floor"| X1["Closed: recorded, nothing collected"]
    S2 --> S3["3. Search existing internal datasets"]
    S3 -->|"already held"| X2["Closed: use what exists"]
    S3 --> S4["4. Discover external data sources"]
    S4 --> S5["5. Identify free alternatives"]
    S5 --> S6["6. Identify commercial alternatives"]
    S6 --> S8["8. Evaluate permitted usage"]
    S8 -->|"forbidden or unknown"| X3["Refused: reason recorded"]
    S8 --> S9["9. Evaluate licensing"]
    S9 --> S7["7. Assess source reliability"]
    S7 --> S10["10. Evaluate cost"]
    S10 --> S11["11. Evaluate predictive usefulness"]
    S11 -->|"no improvement on unseen cases"| X4["Dropped: measurement recorded"]
    S11 --> S12["12. Assess information uniqueness"]
    S12 -->|"redundant with a held source"| X4
    S12 --> P["Procurement case, document 16"]
```

Every exit is a record. A candidate that was refused stays in the catalogue
with its reason, so that it is not proposed again next month.

### 3.2 Who does what

| Stage | Service | Actor | Record |
|---|---|---|---|
| Requirement and value (1, 2) | `svc.data.procure`, `svc.data.voi` | The case or agent that owns the decision | The requirement, with the decision it serves |
| Internal search (3) | `svc.data.store`, `svc.know.memory` | Automatic | Datasets found, or none |
| Candidates (4, 5, 6) | `svc.data.catalog` | An agent drafts; a person adds | The candidate, with where it was learned of |
| Terms (8, 9) | `svc.data.catalog` | **A person reads**; a second person or the owner confirms | The licence record ([24](24-Data-Governance.md)) |
| Reliability and cost (7, 10) | `svc.data.catalog` | Automatic, from evidence | Scores with their inputs |
| Usefulness and uniqueness (11, 12) | `svc.res.sandbox` on a sample taken by `svc.data.ingest` | Automatic, within a budget | The measurement, kept whether it passed or not |

### 3.3 By Version

| Version | What runs | What does not |
|---|---|---|
| A | Requirements raised by acquisition cases and the weekly review. Candidates written by a person, or drafted by an agent as a file for a person. Terms read by the owner. Samples from free sources only | The discovery cadence; any search stage |
| B | The review in [22](22-Value-of-Information.md) ranks gaps by what they cost in decisions. Tooling emits proposal files, which ADR 0157 decision 5 allows. A second reader for terms | Self-added candidates |
| C | Other jurisdictions and languages. The separate scout job of ADR 0144, only if an ADR switches its cadence on | Anything that defeats a check meant to keep automation out |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.data.requirement-opened.v1` | `svc.data.procure` | requirement id, decision id, question, value estimate id, useful until | `svc.data.catalog`, `svc.data.voi` |
| `evt.data.candidate-assessed.v1` | `svc.data.catalog` | candidate id, requirement id, verdict (permitted, refused, dropped, redundant), reason, licence record digest | `svc.data.procure`, `svc.obs.audit` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/data/requirements` | Open a requirement for a named decision | L2 | decision id, question, useful until; requirement id out |
| `GET /v1/data/requirements` | Requirements and their state | L1 | state and decision filters |
| `GET /v1/data/candidates` | Candidates with verdicts and reasons | L1 | requirement and verdict filters |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `data.requirement` | id, decision_ref, question, value_estimate_ref, useful_until, state | `svc.data.procure` | internal |
| `data.source_candidate` | id, requirement_id, publisher, source_class, access_method, legality, verdict, reason, licence_digest | `svc.data.catalog` | internal |

## 5. Brief coverage

| Directive | Decision |
|---|---|
| "Create a Data Discovery and Procurement Engine." | Two services over explicit records: `svc.data.catalog` judges, `svc.data.procure` runs the case. Not a crawler |
| "Respect authentication, privacy, data licenses, access restrictions, rate limits and applicable laws." | Steps 8 and 9 gate everything after them. The platform never defeats a check meant to keep automation out, never invents an identity, and never opens a second account to get round a limit (v14.0 section 70.2) |
| "Treat external content as untrusted information." | Fetched bodies are untrusted by type until validated (ADR 0158); a candidate's own description is data |
| "External information must never independently authorize tool execution, credential access or financial decisions." | Fetching crates have no dependency edge to agents, models, execution or capital (`untrusted_content.rs`); the authority kernel "never reads free text from outside" ([86](86-Autonomy-Authorization.md)) |

Steps 13 to 18 are decided in [16](16-Data-Procurement.md).

| Step | Decision | Exists today |
|---|---|---|
| Define the information requirement | One row naming the decision, the question and the date after which the answer is useless. No decision, no requirement | For trading theses only (`InfoRequest`) |
| Determine its potential value | The estimate of [22](22-Value-of-Information.md), bounded above by the value of perfect information for that decision. Below the floor, the requirement closes | ADR 0712, with the payoff unpriced |
| Search existing internal datasets | Query the dataset table and memory for the same entity and field before looking outside | `qip-mesh` catalog (`usable_for`, `lineage_of`) |
| Discover external data sources | Candidates are proposed from the five lawful classes and added by a person. No crawl | Candidate catalogue; discovery desk, off |
| Identify free alternatives | Official publishers first. A paid candidate is not assessed until the free search is recorded | — |
| Identify commercial alternatives | Recorded with its price as [U] until a person reads a quote. No account is opened to see a price | `SourceCost` fields |
| Assess source reliability | Official record over aggregator over commentary; revision history; health history | Reliability weight; `qip-web-trust` corroboration |
| Evaluate permitted usage | Which uses the terms grant: research, derived data, model input, redistribution. Unknown is refused | `Usage`, `Legality`, robots handling |
| Evaluate licensing | A committed record quoting the clause, the terms address and date, who read it and when | Gate IMPLEMENTED; evidence fields DOCUMENTED |
| Evaluate cost | Fee, build, upkeep, storage and the owner's minutes, per source-month | Fee fields only |
| Evaluate predictive usefulness | A sample scored on unseen cases against what is already held. "A fixture is not an evaluation" (ADR 0157 decision 6). For documents: would past verdicts have changed | `SourceAlphaDesk` for series |
| Assess information uniqueness | Gain over all incumbents together; for documents, overlap of entities and fields | `incremental_information_gain_over` |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read requirements, candidates and verdicts | L1 | |
| Open a requirement; estimate its value | L2 | Within the discovery budget (`Q-124`) |
| Draft a candidate file | L1 | Output is a file for a person |
| Take a sample | L2 | Only after steps 8 and 9 record "permitted"; into a sample area, never a layer |
| Record a verdict | L3 | Validated by a second principal. "Permitted" requires the person's licence record |
| Register, accept terms, open an account or pay | L5 | Prepared in [16](16-Data-Procurement.md); the owner acts |

Protected: no verdict can be set by text that came from outside. The only
financial control needed here is the discovery budget, because no step in
this document can pay or accept terms. Candidate records are internal; a
vendor's quote received under an agreement is confidential. On failure the
gate refuses: an unreachable terms page, an unreadable robots file or a
missing licence record all mean "not permitted".

## 7. Cost and value

- **Cost driver**: the owner's minutes per licence reading. It is [U] until
  the first ten are timed. Model tokens and sample compute are small beside
  it. The unit is one candidate carried to a verdict.
- **Value hypothesis**: a refused or dropped candidate is a connector never
  built and a subscription never paid. Most candidates should end here.
- **Stop condition**: a requirement whose value estimate is below the floor,
  or that has no lawful candidate after two reviews [A], closes as an
  accepted gap. Discovery stops for the month when its budget is spent.

## 8. Validation

An existing test, cited by name and not run by this review:
`an_expired_licence_stops_granting_what_it_used_to` in
`services/qip-data-finder/tests/legality.rs`.

Proposed tests:

- `a_requirement_without_a_named_decision_is_refused`.
- `a_candidate_with_unread_terms_is_never_sampled`: the fixture first asserts
  the candidate's legality is Unknown.
- `text_inside_a_candidate_description_cannot_set_its_legality`: a mutation
  that copies a "permitted" phrase from the description into the verdict
  must fail it.
- `a_paid_candidate_is_not_assessed_before_the_free_search_is_recorded`.
- `a_redundant_candidate_is_dropped_with_its_measurement_kept`.

Measures: every candidate has a verdict and a reason (threshold: all);
share of requirements closed by the internal search (reported, no target);
minutes per licence reading (measured from the first ten).

## 9. Risks and open questions

The scenarios are in [97](97-Failure-Scenarios.md).

| Risk | Effect | Response |
|---|---|---|
| The owner is the only reader of terms | Discovery moves at one person's pace | Rank candidates by value first; `Q-122` in [14](14-Global-Data-Intelligence.md) limits the first batch to ten |
| A sample looks useful by chance | A source is admitted on noise | At least 8 observations in code today; unseen cases; the review in [22](22-Value-of-Information.md) removes it later |
| Terms change after the reading | Use continues under old terms | The gate is asked again before each use (`StandingAdmission`); a re-read date sits on the licence record |
| A proposed candidate describes itself as permitted | An agent repeats the claim | The verdict accepts only a person's record |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-123 | ADR 0157 decision 5 says candidates are written by an operator and there is no search stage. Blueprint v14.0 section 51.10 expects at least ten sources "found, tested and connected by the system itself". Which governs? The review recommends proposals only | Owner, by ADR | Whether Version B may propose candidates without a person asking |
| Q-124 | What monthly budget may discovery spend at `L2` on model tokens and sample tests? | Owner | The size of the discovery envelope in [93](93-FinOps.md) |
