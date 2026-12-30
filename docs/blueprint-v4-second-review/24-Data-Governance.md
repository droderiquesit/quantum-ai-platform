# 24 — Data Governance

The rules data lives under: its class, its lineage to a raw object, its
licence, how long it is kept, how hostile content is contained, and which
model may read what. Stores and layers are in
[23](23-Data-Architecture.md); secrets in [20](20-Secrets-Management.md);
the wider security design in [89](89-Security-Architecture.md) and legal
duties in [90](90-Compliance-Governance.md).

## 1. Verdict

- **Governance is strong where the data is public and absent where it will be
  private.** Licensing is checked before a source is used, fetched content is
  untrusted by type, personal data is screened at the source, and nine
  retention classes are code. None of it handles a confidential document. The
  existing class describes a licence, not a duty of confidence, and a search
  of the crates finds no handling of a data room or a confidentiality
  agreement [V]. `qip-confidential` is statistical disclosure control between
  cells; its own documentation is headed "This is not confidential computing".
- **Five classes, assigned at intake**: public, internal, confidential under
  an agreement, personal, secret. The stricter class wins on every join and
  nothing is downgraded automatically. Class `ADD` for classification and the
  reader policy in `svc.sec.guard`; `IMPROVE` for licence records in
  `svc.data.catalog`. Priority `P0`: both must exist before the first
  data-room document is opened (`BP4-D22`).
- **Every decision-ready fact traces to a raw object and a licence record.**
  The committed licence record stays the one source of truth (ADR 0157); the
  database holds a pointer by digest.
- **Which model tier may read a confidential document is the owner's
  decision** (`OD-12`). Until it is made: only a tier whose retention terms
  the owner has read and accepted, or a local model. One vendor's newest large
  tiers require thirty-day retention (`R-27`).
- **Secrets are never data.** Secrets never enter a vector store, a prompt or
  a log. One found in a document or a message is redacted at intake and
  treated as leaked.
- **Do not build**: a metadata platform or a validation framework (both
  `HOLD` in [100](100-Technology-Selection.md)); profiles of natural persons;
  automatic downgrading of a class.

## 2. What exists today

Paths are under `backend/crates/`.

| Thing | Path | State | Note |
|---|---|---|---|
| Licensing gate before use | `services/qip-data-finder/src/admission.rs`, `legal.rs` | IMPLEMENTED, TESTED | Declared, ambiguous or refused; asked again before each use |
| Licence record that quotes the terms | ADR 0157 decisions 1 to 3 | DOCUMENTED | Five sources are grandfathered by a ratchet; the evidence fields are not in code [V] |
| Usage and entitlement | `libs/qip-contracts/src/governance.rs` | IMPLEMENTED, TESTED | Research, Derive, Trade, Redistribute, RealTime; an entitlement can expire |
| Licensing class | `libs/qip-financial/src/quality.rs` | IMPLEMENTED, TESTED | Public, Internal, Licensed, Restricted, Synthetic: a licence axis |
| Untrusted by type | `libs/qip-core` (`untrusted`), ADR 0158 | IMPLEMENTED, TESTED | The acceptance suite `untrusted_content.rs` holds that fetching crates have no edge to agents, models, execution or capital |
| Poisoning and corroboration | `services/qip-web-trust/src/poisoning.rs`, `corroboration.rs` | IMPLEMENTED, TESTED | Quarantine with a reason; reputation decay; a data-only path; official record over aggregator over commentary. Pure logic |
| Personal data | `services/qip-data-finder/src/personal_data.rs`, `services/qip-web-trust/src/personal_data.rs`, `services/qip-ingest-fabric/src/compliance.rs` | IMPLEMENTED, TESTED | A source carrying personal data on natural persons is not registered; minimised at extraction; a second fence at storage; a takedown workflow |
| Takedown propagation | `services/qip-web-trust/src/takedown.rs` | IMPLEMENTED, TESTED | To derived features, with an audit trail |
| Retention classes | `libs/qip-events/src/retention.rs` (ADR 0089) | IMPLEMENTED, TESTED | Nine classes. "Data with no class does not get written" |
| Pass-through of external payloads | `services/qip-ingest-fabric/src/passthrough.rs` | IMPLEMENTED, TESTED | "Every connector discards the raw external payload after distillation" |
| Lineage and catalogue for market data | `services/qip-mesh` (`lineage_of`, `impacted_by`); the event envelope's lineage | IMPLEMENTED, TESTED | ADR 0707 declines a managed catalogue: "lineage is carried by the hash-chained event log" |
| Data objectives | ADR 0683 | DOCUMENTED, Proposed | Six declared; lineage completeness and re-fetch health are measured; four say they are unbuilt |
| Document confidentiality; a reader policy by model tier; destruction on request | — | Absent | |

## 3. Design

### 3.1 Classification

```mermaid
flowchart TB
    B["Outside bytes: mail, document, connector payload"] --> G["svc.sec.guard"]
    G --> C{"Classify at intake, before any model reads"}
    C --> PUB["public"]
    C --> INTL["internal"]
    C --> CONF["confidential under an agreement"]
    C --> PERS["personal"]
    C -->|"a secret is found"| RED["Redacted, reported, never stored as data"]
    PUB --> L["Lineage edge to the raw object"]
    INTL --> L
    CONF --> L
    PERS --> L
    L --> RP{"Reader policy: class against reader"}
    RP -->|"allowed"| USE["Read by a service or a model tier"]
    RP -->|"not allowed"| REF["Refused and recorded"]
```

| Class | What it is | Who may read | Model tier | Storage | Retention |
|---|---|---|---|---|---|
| public | Published under terms that allow this use: filings, statistics, registries | Any service | Any tier the licence allows | Any layer | By the licence; a world document is a reference, not a copy |
| internal | Made by the platform, or received with no duty of confidence: alert mail, scores, forecasts | The platform's services | Any tier whose terms are accepted | Any layer | By retention class |
| confidential under an agreement | Received under a duty of confidence: a data room, a memorandum, a target's statements | The case's services and the owner | Only a tier whose retention terms the owner accepted, or a local model (`OD-12`) | Encrypted; an index scoped to the case and deleted with it | As the agreement says; destroyed on request (`Q-137`) |
| personal | About an identifiable natural person: a seller's contact, an employee or customer list | Only the purpose it was given for | As confidential, and minimised before a model reads it | Not in general memory; reduced to an entity where possible | Only as long as the purpose (`Q-138`) |
| secret | Grants access: a key, a token, a password | `svc.id.secrets` only | Never | The secret store only | Rotated; never archived as data |

Rules:

1. The class is assigned by the channel and the declared source, before any
   model reads a byte. A document of unknown class is confidential.
2. A derived record takes the strictest class of its inputs. Summaries and
   embeddings are derived records.
3. There is no automatic downgrade. A figure that later appears in a public
   filing is a new public fact with its own lineage; the old row is
   unchanged.
4. The class is a column on the raw object and the dataset, and the model
   gateway enforces it: `svc.ai.gateway` refuses a call whose input class the
   tier may not read. The caller is not trusted to check. The check itself is
   an attribute decision made by `svc.sec.policy`; the pairs it reads change
   only by a request the owner approves.

### 3.2 Lineage and attribution

Every derived record has an edge to its inputs, with the transformation and
its rule version. A fact enters the DECISION READY layer only with a path back
to a raw object and to a licence record. Every fact shown to the owner
carries its source, the licence digest, the retrieval time and, for an
extracted value, the page or span. Without a citation it is not shown. A
quarantine or a takedown walks the edges forward and flags the claims and
decisions that stood on the withdrawn source.

### 3.3 Licence records

The committed file is the record, in the form ADR 0157 decision 1 gives: the
terms' address and date, who read them and when, and the clause quoted. The
database row is a pointer: source, digest of the file, permitted uses,
re-read date. Three fields are added for the new mission, because the
existing uses do not ask them: may a model read it, may it be stored, and
what must be deleted when the licence ends. A source whose digest does not
match the committed file is not used.

### 3.4 Retention

Bounded retention is a standing product decision. "Warehousing the world is a
legal liability and a storage cost the evidence does not need"
(`passthrough.rs`).

| Kind | Rule | Basis |
|---|---|---|
| World documents: filings, releases, pages | Manifest and hash kept; the body is never copied | ADR 0180 decision 4; ADR 0416 |
| Alert mail | Held; kept while a case cites it, otherwise deleted after twelve months [A] | New; needs a class (`Q-136` in [23](23-Data-Architecture.md)) |
| Confidential documents | As the agreement requires; destroyed on request with a destruction record. The decision keeps its conclusions and page citations, not the body | `Q-137` |
| Personal data | Only for its purpose; deleted on schedule; a takedown propagates | v14.0 section 51.3; `takedown.rs` |
| Layers after RAW | Bounded per layer ([23](23-Data-Architecture.md)) | The nine classes |
| Decision records and their evidence pointers | Permanent | The hash-chained record |
| Audit evidence | Locked retention in the archive | [90](90-Compliance-Governance.md) |

### 3.5 Poisoning defences

`svc.sec.guard` treats every outside byte as hostile.

| Layer | Defence | Exists today |
|---|---|---|
| Type | Outside bytes are untrusted by type until validated | Yes (ADR 0158) |
| Structure | Fetching code has no path to agents, models, execution or capital; a body cannot invoke a tool, change a policy or spend a budget | Yes |
| Content | Text is screened for instructions and passed to a model as quoted data; extraction returns text, and an amount only as the place where it stands | New |
| Corroboration | Official record over aggregator over commentary; one unverified source may inform and may not decide | Yes, as logic |
| Reputation | Quarantine with a reason; a quarantined source is not contacted again | Yes, as logic |
| Provenance | Content hash, licence snapshot, sender checks for mail | Partly; mail is new |
| Memory | Nothing from outside reaches long-term memory without a class and lineage; a withdrawn source withdraws its claims | The subject of ADR 0484 |
| Arithmetic | Extracted financial figures must reconcile, or the document is rejected | New ([50](50-Financial-Due-Diligence.md)) |

### 3.6 By Version

| Version | Added |
|---|---|
| A | The five classes, the reader policy, lineage edges, licence pointers, retention rules for the kinds Version A holds, screening of mail and documents |
| B | A destruction workflow with a record the counterparty can be given; a personal-data inventory for an owned company's records, with counsel; a second reader for licences |
| C | Tenancy per company; rules per jurisdiction; an outside audit of lineage |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.data.classification-assigned.v1` | `svc.sec.guard` | object hash, class, basis (channel, declared source or content finding) | `svc.data.store`, `svc.ai.gateway` |
| `evt.data.source-quarantined.v1` | `svc.sec.guard` | source id, reason, evidence, claims and decisions affected | `svc.data.catalog`, `svc.data.ingest`, `svc.know.memory` |
| `evt.data.retention-applied.v1` | `svc.data.quality` | rule id, objects deleted or archived, destruction record hash | `svc.data.store`, `svc.obs.audit` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/data/lineage/{id}` | The path from a fact or a decision back to raw objects and licence records | L1, subject to classification | edges, sources, licence digests |
| `GET /v1/data/licences` | Licence pointers with permitted uses and re-read dates | L1 | source filter |
| `POST /v1/data/takedowns` | Record a takedown or destruction request and walk its lineage | L3 to record; deletion as in section 6 | object or source, basis, requester |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `data.lineage_edge` | child_id, parent_id, transformation, rule_version, at | `svc.data.quality` | internal |
| `data.licence_ref` | source_id, record_digest, permitted_uses, model_input, storage, reread_at | `svc.data.catalog` | internal |
| `data.retention_rule` | id, kind, class, period, basis, action | `svc.data.quality` | internal |
| `data.reader_policy` | class, reader, allowed, approval_id | `svc.sec.guard` | internal |

## 5. Brief coverage

The other fifteen items of the brief's design list, its nineteen technologies
and the nine layers are decided in [23](23-Data-Architecture.md).

| Design | Decision | Exists today |
|---|---|---|
| Data lineage | An edge per derivation, from a decision's evidence back to the raw object. A quarantine or takedown walks it forward | Envelope lineage; `lineage_of` and `impacted_by` |
| Source attribution | Source, licence digest, retrieval time and page or span on every fact shown. No citation, not shown | `DataReference`; span citations are new |
| Data quality monitoring | Per source and dataset: completeness, parse success, duplicate rate, freshness against its bound, quarantine rate, drift class. Typed checks and SQL assertions, no framework | `SourceQuality`; windowed health; two measured objectives in ADR 0683 |
| Data catalogs | Two tables: sources with licence pointers, and datasets. No platform | Candidate catalogue; mesh catalog |
| Data retention | By class and kind, always bounded; a deletion leaves a record | Nine retention classes |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read lineage, licences and classes | L1 | The reader's class must allow it |
| Assign a class at intake; quarantine a source or a record; delete under an approved retention rule | L3 | By rule; on doubt, the stricter class |
| Commit or change a licence record | L4 | Written by a person who read the terms; it enables an outside integration |
| Downgrade a class | L4 | A second principal; none by default (`Q-139`) |
| Change a retention rule | L4 | `L5` if it shortens a period that covers audit evidence |
| Destroy confidential documents on a counterparty's request | L5 | Irreversible, and an obligation under an agreement: the owner confirms |
| Change the reader policy | L5 | A security policy change ([86](86-Autonomy-Authorization.md)) |

- **Protected**: confidential documents, personal data, the licence records
  and the reader policy.
- **Financial control**: none is spent here; the cost of a stricter tier or a
  local model is carried by model routing ([31](31-Model-Routing.md)).
- **On failure the stricter answer applies**: an unknown class is
  confidential; an unreachable reader policy means no model reads anything
  above internal; a licence that cannot be confirmed pauses its source.

## 7. Cost and value

- **Cost**: four small tables and rules at intake. The cost that matters is
  the restriction: a confidential document may be read only by a tier with
  accepted terms or by a local model, which may be dearer or weaker. Both
  prices are [U].
- **Unit**: owner minutes per licence reading and per agreement read.
- **Value hypothesis** [A]: one data-room document retained by a provider
  against an agreement, or leaked, would cost more than the platform spends
  in a year and would end deal flow from that broker.
- **Stop condition**: none for classification and the reader policy; they
  are preconditions. Lineage between the middle layers may be dropped if
  nobody queries it after two reviews; the edges to RAW and to the decision
  stay.

## 8. Validation

Existing tests, named and not run here: the acceptance suite
`untrusted_content.rs`; `services/qip-data-finder/tests/personal_data.rs`.

Proposed tests:

- `a_document_with_no_declared_class_is_confidential`.
- `a_model_call_whose_input_class_the_tier_may_not_read_is_refused_at_the_gateway`:
  the fixture first asserts the tier has no accepted terms.
- `a_derived_record_takes_the_strictest_class_of_its_inputs`: a mutation
  that takes the first input's class must fail on a fixture whose second
  input is stricter.
- `a_secret_found_in_a_document_never_reaches_an_index_a_prompt_or_a_log`.
- `a_fact_without_a_path_to_a_raw_object_is_not_decision_ready`.
- `a_takedown_flags_every_derived_record_and_every_decision_that_cited_it`.
- `a_source_whose_licence_digest_differs_from_the_committed_file_is_not_used`.
- `a_deletion_under_a_retention_rule_leaves_a_record`.

Measures: decision-ready facts with complete lineage, all; confidential
objects read by a tier without accepted terms, none; live sources whose
re-read date has passed, none; destruction requests completed inside the
agreement's period, all.

## 9. Risks and open questions

The scenarios are in [97](97-Failure-Scenarios.md).

| Risk | Effect | Response |
|---|---|---|
| A confidential document reaches a tier that retains it | A breached agreement | Enforcement at the gateway by class; deny by default; `OD-12` |
| Hostile text in a listing or a data-room file steers an agent | A wrong or harmful action is proposed | The eight layers of section 3.5; the authority kernel reads no outside text |
| An employee or customer list enters memory | Personal data held without a purpose | Minimised at intake; scoped to the case; `Q-138` |
| The channel rule gives the wrong class | Over-restriction, or exposure | The stricter class on doubt; a downgrade only at `L4` |
| A secret is pasted into a document or a message | A credential in a store or a prompt | Redaction at intake; the secret is rotated as leaked |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-137 | How long is a document received under a confidentiality agreement kept after a deal dies, and what proof of destruction do counterparties expect? | Counsel; the owner | The retention rule for confidential documents |
| Q-138 | Which personal data is unavoidable in acquisition research (sellers, brokers, employees in a data room), and on what lawful basis is each kind held? | Counsel | Holding any personal field; the relationship records of [47](47-Deal-Origination.md) |
| Q-139 | Who is the second principal for a downgrade of class, and is any downgrade allowed in Version A? The review recommends none | Owner | Any reuse of a confidential figure outside its case |
