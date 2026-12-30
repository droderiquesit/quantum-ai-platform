# 45 — Private Equity Architecture

The plane that finds, values, finances and examines businesses, and what it
is allowed to do. The pipeline that runs a single case is in
[46](46-Business-Acquisition-Engine.md); sourcing is in
[47](47-Deal-Origination.md) and [48](48-Business-Discovery.md); valuation in
[49](49-Business-Valuation.md); financing in
[55](55-Acquisition-Financing.md); investing in funds in
[66](66-Private-Equity-Fund-Investing.md).

## 1. Verdict

- **The brief calls this a primary business capability of the platform, and
  the repository has the first piece of it.** Until 2026-12-30 it had none:
  every mention of private equity was about holding a fund interest. That day
  brought a screen that takes a company's figures, cuts the unsupported
  earnings and asks what debt the rest can carry. No seller, lender, listing,
  document or case is modelled yet. Class `ADD`, priority `P1`.
- **It is built as a research plane, not a transacting one** (`BP4-D06`). It
  reads lawful sources, computes, drafts and tracks. Every act that reaches
  another person, from a first enquiry to a signature, is the owner's at
  `L5`.
- **Of twenty-two transaction types, three are modelled in Version A**: the
  purchase of an entire small business as an asset purchase or a stock
  purchase, and a search-fund-style sponsored purchase for the larger
  profile. The other nineteen are recorded as designs with the trigger that
  would build them.
- **The honest base rate is unfavourable and the design says so.** About
  58% of funded searchers ever acquire a company, 48% in a recent cohort
  (`R-16`, `R-17`), and reported returns are for those who did. The plane's
  first product is a well-argued "no".
- **Every case answers "is building a competing company more economical?"**
  The brief's last question is the cheapest protection against overpaying,
  and it is computed, not discussed.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Asset classes that include private equity; a ladder of holdings | `backend/crates/libs/qip-financial/src/asset_class.rs`, `ladder.rs` | IMPLEMENTED, TESTED | Classification only |
| Commitments, capital calls and dated marks on illiquid holdings | `backend/crates/runtime/qip-kernel/src/asset_class_registry.rs` | IMPLEMENTED, TESTED | The fund-investor's view |
| An agent that reports past-due calls and stale marks | `backend/crates/agents/qip-investment-agents/src/private_markets_brain.rs` (118 lines) | IMPLEMENTED, TESTED | Its own comment says lifecycle stage has no source |
| Entity resolution; a bitemporal knowledge graph | `backend/crates/services/qip-entity-resolution`, `qip-world-model` | IMPLEMENTED, TESTED | Reusable for companies and people |
| Evidence records; licence records before a source is used | `backend/crates/libs/qip-evidence`, `backend/crates/services/qip-data-finder` | IMPLEMENTED, TESTED | The discipline listings and documents need |
| A first screen: verified earnings, cash after a paid manager, loan and fee, six bad cases, and the highest price that still passes | `backend/crates/services/qip-private-markets`, run by `qip deal screen` | IMPLEMENTED, TESTED | On figures typed into a file. It "contacts nobody and commits nothing" [V] |
| A listing, a seller, a case with a state, a document, a diligence finding, a register of lenders | — | Absent | |
| Buying a business as a way to earn | Blueprint v14.0 section 47.1, way P13 | DOCUMENTED, one line | Allowed only from the last stage, 250,000 dollars of capital. A purchase with borrowed money comes long before that (`OD-02`) |

## 3. Design

### 3.1 The plane

```mermaid
flowchart TB
    subgraph IN["Lawful inputs"]
        M["Alert mail the owner subscribed to"]
        P["Public registries and filings"]
        D["Documents the owner receives"]
    end
    subgraph ACQ["Acquisition research plane"]
        S["svc.acq.sourcing"] --> SC["svc.acq.screening"]
        SC --> V["svc.acq.valuation"]
        V --> F["svc.acq.financing"]
        F --> DD["svc.acq.diligence"]
        DD --> ST["svc.acq.structuring"]
        PL["svc.acq.pipeline: case state and memo"]
        REL["svc.acq.relationships: counterparties, never contacted by software"]
    end
    IN --> S
    D --> DD
    S -.-> PL
    SC -.-> PL
    V -.-> PL
    F -.-> PL
    DD -.-> PL
    ST -.-> PL
    PL --> CH["svc.risk.challenge"]
    CH --> AU["svc.sec.authority"]
    AU --> OW["Owner decides and acts"]
    OW -->|"attests what was done"| PL
```

All seven analysis services are one crate, `qip-private-markets`, in one
process in Version A. The crate exists; five of the seven do not yet. `svc.acq.relationships` lives in `qip-registry` because
it shares the counterparty and consent records with the account registry.

### 3.2 The records

```mermaid
erDiagram
    COMPANY ||--o{ LISTING : "is offered in"
    COMPANY ||--o{ DEAL : "is the subject of"
    DEAL ||--o{ DOCUMENT : "collects"
    DOCUMENT ||--o{ FINANCIAL_FACT : "yields"
    FINANCIAL_FACT ||--o{ ADJUSTMENT : "is adjusted by"
    DEAL ||--o{ VALUATION : "has"
    VALUATION ||--o{ STRUCTURE : "is financed by"
    STRUCTURE ||--o{ STRESS_RESULT : "is tested by"
    DEAL ||--o{ FINDING : "accumulates"
    DEAL ||--o{ MEMO : "is summarized in"
    DEAL }o--o{ COUNTERPARTY : "involves"
    COMPANY {
        uuid id
        string legal_name
        string industry_code
        string jurisdiction
    }
    DEAL {
        uuid id
        string stage
        string thesis
        string dead_reason
    }
    FINANCIAL_FACT {
        uuid id
        string line_item
        string period
        decimal amount
        string provenance
    }
```

Two properties are carried by every record in the plane:

- **Provenance on every number.** A financial fact is seller-reported,
  independently verified, estimated, or a platform assumption
  ([49](49-Business-Valuation.md)). Arithmetic keeps the weakest class of
  its inputs.
- **Confirmed versus speculative.** A company is a confirmed business for
  sale only when a listing or a seller's own statement says so. A company
  inferred to be a possible seller is a candidate, and is never presented
  as for sale ([48](48-Business-Discovery.md)).

### 3.3 Where it may look

The brief asks for opportunities to be evaluated domestically and
internationally where legally and operationally appropriate. In Version A
that means the owner's own country only: the lending rules researched
(`R-58` to `R-65`) are national, and a cross-border purchase adds tax,
employment and ownership law that the platform cannot assess. A foreign
candidate may be recorded and screened; it cannot pass the screen "can this
owner lawfully and practically own it" without counsel.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.deal-stage-changed.v1` | `svc.acq.pipeline` | deal id, from, to, reason, evidence links, actor | The command center, `svc.acct.finops` |
| `evt.acq.memo-issued.v1` | `svc.acq.pipeline` | deal id, memo id, recommendation, the seventeen answers with evidence classes | `svc.risk.challenge`, the approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals` | The pipeline | L1 | stage and criteria filters |
| `GET /v1/acq/deals/{id}` | One case with everything attached | L1 | — |
| `POST /v1/acq/deals/{id}/stage` | Move a case | L2 for research stages; L5 for any stage that follows an outside act | stage, reason; an attestation for owner-acted stages |
| `GET /v1/acq/deals/{id}/memo` | The decision memo | L1 | — |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.company` | id, legal_name, industry_code, jurisdiction, resolved_entity_id | `svc.acq.pipeline` | internal; confidential once documents arrive |
| `acq.deal` | id, company_id, stage, thesis, profile, dead_reason, opened_at | `svc.acq.pipeline` | confidential |
| `acq.memo` | id, deal_id, version, recommendation, answers, challenge_id | `svc.acq.pipeline` | confidential |

## 5. Brief coverage

### 5.1 The twenty-two transaction types

| Type | Position | What is needed before it is modelled |
|---|---|---|
| Entire business acquisitions | Version A | — |
| Majority ownership | Design | A partner and a shareholders' agreement: counsel |
| Minority ownership | Design | The same; and no control, which changes every screen |
| Strategic investments | Design | A strategy that an investment serves |
| Management buyouts | Design | The owner inside a company |
| Leveraged buyouts | Version A in its small form (table 5 of [55](55-Acquisition-Financing.md)) | Larger forms need institutional lenders |
| Search fund investments | Version B, as research | `OD-05`, `OD-14` |
| Corporate carve-outs | Design | A seller that is a corporation; transition services |
| Distressed acquisitions | Design | Insolvency counsel; a much shorter clock |
| Asset acquisitions | Version A | — |
| Stock acquisitions | Version A | Liabilities travel with the stock: diligence weight rises |
| Intellectual property acquisitions | Design | Title and valuation specialists |
| Acqui-hires | Design | Employment counsel; this is a material employment decision |
| Joint ventures | Design | A named partner |
| Strategic partnerships | Design | A named partner |
| Business combinations | Design | Two owned companies |
| Add-on acquisitions | Version B | One owned company ([64](64-Mergers-and-Acquisitions.md)) |
| Roll-up strategies | Version C | Several, and proof the first worked ([65](65-Roll-Up-Strategies.md)) |
| Private equity fund investments | Judged on paper in Version A (Phase 22); a commitment waits for Version C | Accreditation and counsel ([66](66-Private-Equity-Fund-Investing.md)) |
| Direct private investments | Design | The same |
| Co-investments | Design | A sponsor relationship |
| Secondary investments | Design | Access to a secondary market |

### 5.2 The seventeen questions every case answers

The decision memo is these questions, in this order. `How` says whether the
answer is computed, read by a model and checked, or only the owner can know.

| Question | Answered by | How | Document |
|---|---|---|---|
| What companies are available for acquisition? | `svc.acq.sourcing` | Listings from lawful channels, deduplicated | [48](48-Business-Discovery.md) |
| Why are they being sold? | `svc.acq.diligence` | The stated reason, recorded as seller-reported, tested against age, trends and filings | [51](51-Commercial-Due-Diligence.md) |
| Are they actually profitable? | `svc.acq.valuation` | Verified earnings from tax returns and bank statements, not the listing | [50](50-Financial-Due-Diligence.md) |
| Is the asking price justified? | `svc.acq.valuation` | A fair value range from several methods | [49](49-Business-Valuation.md) |
| Can the business support acquisition debt? | `svc.acq.financing` | Coverage at historical cash flow after the owner's pay | [55](55-Acquisition-Financing.md) |
| How much buyer capital would be necessary? | `svc.acq.financing` | Injection, costs, working capital and reserves | [55](55-Acquisition-Financing.md) |
| What financing structures are available? | `svc.acq.financing` | Structures that survive the rules and the stresses | [55](55-Acquisition-Financing.md) |
| Which investors or lenders might be suitable? | `svc.acq.relationships` | A matched list for the owner; nobody is contacted | [56](56-Lender-Discovery.md), [57](57-Investor-Discovery.md) |
| Can the platform improve the business? | `svc.ops.transformation` | Initiatives with a baseline and a cost, counted at zero until verified | [60](60-Business-Transformation.md) |
| Can operations be automated? | `svc.ops.transformation` | A process inventory against what models do reliably | [60](60-Business-Transformation.md) |
| Can revenue be increased? | `svc.acq.diligence` | Evidence from customers and the market, not a growth rate | [51](51-Commercial-Due-Diligence.md) |
| Can expenses be reduced? | `svc.acq.diligence` | Line by line, with what each cut breaks | [52](52-Operational-Due-Diligence.md) |
| Can the company operate without the original owner? | `svc.acq.diligence` | Who holds the customers, the licences and the knowledge | [52](52-Operational-Due-Diligence.md) |
| Can the business scale? | `svc.ops.transformation` | The constraint that binds first | [63](63-Business-Scaling.md) |
| What could cause the acquisition to fail? | `svc.risk.challenge` | The failure scenarios that apply, with the stress results | [97](97-Failure-Scenarios.md) |
| What is the potential exit value? | `svc.acq.valuation` | A range, discounted for the time and the chance of getting there | [68](68-Exit-Strategies.md) |
| Is building a competing company more economical? | `svc.ops.ventures` | Cost and time to build the same cash flow, against the price | [70](70-Business-Creation.md) |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read a listing, a filing, a document the owner supplied | L1 |
| Screen, value, model financing, draft a memo, draft a message | L2 |
| Contact an owner, broker, lender or investor; sign a confidentiality agreement; request documents | L5: the owner |
| Issue a letter of intent; make or accept an offer; sign anything | L5: the owner, with counsel |
| Close | L5: the owner, counsel, the lender |

The plane holds no mail-sending credential, no signature capability and no
payment capability. A draft is a document in the owner's inbox.
Confidential documents are classified at intake and read only by a model
tier the owner has accepted for that class (`OD-12`,
[24](24-Data-Governance.md)).

## 7. Cost and value

Cost in Version A is model tokens for reading documents and the owner's
time. The unit is cost per acquisition evaluated
([93](93-FinOps.md)). Value, if it works: one good purchase, or several bad
ones avoided, either of which exceeds years of platform cost. Stop
condition: two quarters in which no screened case reaches the owner with a
recommendation the owner finds useful ends the build of anything beyond
sourcing and screening.

## 8. Validation

- Each service's deterministic outputs are tested against worked examples;
  the financing tables are the first.
- `a_candidate_is_never_presented_as_a_business_for_sale`,
  `a_number_inherits_the_weakest_provenance_of_its_inputs`,
  `no_stage_that_follows_an_outside_act_is_entered_without_an_attestation`,
  `the_plane_links_no_crate_that_can_send_mail_or_sign`.
- The memo's seventeen answers are scored after the fact where an outcome
  exists: a deal the owner pursued, or one somebody else bought.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Deal fever: effort spent makes a deal feel good | Overpaying | The memo leads with reasons not to proceed; the challenger is independent |
| Seller figures treated as facts | A price built on fiction | Provenance on every number; add-backs need a document |
| A model misreads a financial statement | A wrong valuation | Arithmetic reconciliation rejects statements that do not balance |
| The plane is used to mass-contact owners | Legal and reputational harm | It cannot contact anyone |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-32 | Which acquisition thesis does the owner want tested first: a small business the owner operates, or a larger one bought with investors? | Owner (`OD-05`) | Phase 3 |
| Q-33 | Does the owner have, or want, relationships with business brokers? A broker's inbound flow is the main lawful channel | Owner (`OD-15`) | Phase 3 |
