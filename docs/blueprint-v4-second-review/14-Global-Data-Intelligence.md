# 14 — Global Data Intelligence

What the platform wants to know, item by item, and for each item the lawful
kind of source, whether a price is known, the Version it enters and the
decision it serves. Finding and judging a source is
[15](15-Data-Discovery.md); acquiring it is [16](16-Data-Procurement.md);
feeds are [21](21-Custom-Data-Feeds.md); whether it earns its place is
[22](22-Value-of-Information.md); storage is [23](23-Data-Architecture.md)
and the rules are [24](24-Data-Governance.md).

## 1. Verdict

- **The repository has a careful gate and almost no data behind it.** Seven
  connectors are compiled, two of them are refused by the licensing gate until
  their terms are read, and the module that holds them says "All seven are
  unreachable in this build" [V]. Five declared sources touch six of the
  brief's 93 items (Foreign exchange, Digital assets, Interest rates, Monetary
  policy, Currency movements, Weather). Nothing exists for the acquisition
  family: no listing, registry, lending or document path.
- **Coverage is a record of gaps, not a target.** Each of the 93 items is one
  row with a source class, a decision and a state. An item with no named
  decision stays a recorded gap and costs nothing (`BP4-D12`). Class
  `IMPROVE` for the coverage record in `svc.data.catalog`; `DEFER` for
  breadth. Priority `P1` for the Version A set, `P3` for the rest.
- **Version A collects for three decisions only** [A]: which businesses to
  screen, what a business is worth, and whether a purchase can be financed.
  The tables in section 5 place 36 items in Version A, 29 in B and 28 in C.
- **Version A pays for no data.** Every Version A source is official and
  public, a mail alert, a document the owner supplies, or the platform's own
  records (`BP4-D10`). At the recommended budget the data envelope is zero
  ([93](93-FinOps.md), `OD-06`).
- **Do not build**: a crawler; a collector that adds sources by itself;
  worldwide or multilingual ingestion in Version A; a licensed market feed
  before a paper strategy has passed validation; any collection from social
  or community sites (ADR 0157 decision 7 admits none).

## 2. What exists today

`TESTED` in this set means a test file names the behaviour. This review ran no
test, so no result is claimed. Nothing is deployed.

| Thing | Path | State | Note |
|---|---|---|---|
| Seven compiled connectors | `backend/crates/services/qip-market-ingestion/src/connector_feed.rs` (`KNOWN_SOURCES`) | IMPLEMENTED, TESTED on recorded fixtures | An exchange ticker, reference exchange rates, two central-bank rate series, weather observations, a prediction-market list, equity bars. HTTPS only, and the in-tree client has no TLS, so each needs the egress proxy, which is not applied |
| Licensing gate and refusal register | `backend/crates/services/qip-data-finder/src/admission.rs` | IMPLEMENTED, TESTED | Five sources declared; two `ambiguous` and refused until their terms are read; four options sources read on 2026-09-19 and refused on their own clauses (ADR 0050) |
| Securities filings | The same file, module comment | DOCUMENTED | The regulator's filing system "could not be read" on 2026-09-20; "nothing was read, so it is neither refused here nor admissible, and no connector was written". Its policy asks for a declared user agent that the transport's fixed one cannot carry |
| Committed candidate list | `data/datasets/source-candidates.json` | IMPLEMENTED | 8 entries: 1 `declared`, 7 `undetermined` on placeholder hosts of the reserved example domain [V] |
| Coverage matrix | `backend/crates/services/qip-ingest-fabric/src/coverage.rs` | IMPLEMENTED, TESTED | 193 member states, 2 observers, 48 territories, 38 offshore centres, 72 languages, nine source classes [V]. A cell with no source is a recorded gap ranked by value of information. No data sits behind it |
| Script and language detection, translation provenance | `backend/crates/services/qip-ingest-fabric/src/multilingual.rs` | IMPLEMENTED, TESTED | Types that record which engine translated a claim. The crate performs no I/O, so nothing is translated |
| Eight physical-world connector placeholders | `backend/crates/services/qip-market-ingestion/src/connectors/mod.rs` | DOCUMENTED | Short placeholder files for commodity flow, energy grid, flights, satellite, ports, public sensors, vessel positions and traffic: "BLOCKED/PARTIAL placeholder connectors" |
| News and document adapter | `backend/crates/services/qip-market-ingestion/src/narrative.rs` | IMPLEMENTED, TESTED | Ships unconfigured and refuses to poll |
| Synthetic market and replay | `backend/crates/services/qip-market-ingestion` | IMPLEMENTED, TESTED | "No licensed feed is subscribed to in this build" |
| Listings, registries, lending data, mail intake | — | Absent | A search of `backend/crates` for mail intake (the words imap, mailbox, inbound mail) finds nothing [V] |

## 3. Design

### 3.1 One record, five lawful classes

`svc.data.catalog` keeps one coverage row per brief item: the decision it
serves or none, the source class, the admitted sources, the Version and a
state (`gap`, `candidate`, `admitted`, `flowing`, `stale`, `retired`). The row
authorizes nothing. A source reaches a running feed only through the case in
[16](16-Data-Procurement.md).

```mermaid
flowchart TB
    subgraph SRC["Lawful source classes"]
        OFF["Official and public: filings, statistics, registries"]
        MAILS["Mail alerts to a mailbox the owner controls"]
        OWN["Documents the owner supplies"]
        OPS["Own operations: books, runs, owned companies"]
        VEN["Licensed vendor: none in Version A"]
    end
    OFF --> ING["svc.data.ingest"]
    MAILS --> MB["svc.id.mail"]
    MB --> ING
    OWN --> DOC["svc.data.documents"]
    OPS --> ING
    VEN -.->|"only after an L5 purchase"| ING
    ING --> G["svc.sec.guard"]
    DOC --> G
    G --> Q["svc.data.quality: nine layers"]
    Q --> DEC["Decisions: screening, valuation, financing, paper research"]
    DEC --> VOI["svc.data.voi: which source changed which decision"]
    VOI --> COV["svc.data.catalog: coverage record"]
    COV -->|"a gap with a named decision"| REQ["svc.data.procure: requirement"]
```

### 3.2 By Version

| Version | Sources | Condition before any byte is read |
|---|---|---|
| A | The securities regulator's filing system within its access rule (`R-23`); official economic statistics; census and business-pattern data; the small-business lending agency's published rules and data; business registries; alert mail (`svc.id.mail`); documents the owner supplies (`svc.data.documents`); the platform's own records | A person has read the terms into a committed licence record (ADR 0157). For alert mail, `OD-15` and `R-46`. For filings, `Q-120` |
| B | A read-only link to an owned company's accounting system ("ASSESS in B", [100](100-Technology-Selection.md)); county and court records; one paid source on trial at a time ([93](93-FinOps.md)) | A business is owned, or income covers the Version A budget ([05](05-Target-Architecture.md)); a procurement case with an `L5` approval for anything paid |
| C | Licensed market feeds; other jurisdictions and languages; physical-world data | A named decision, a measured benefit against what is already held, and the kill rule of [22](22-Value-of-Information.md) |

### 3.3 What "continuously expanding" means here

The list of recorded requirements and gaps grows whenever a decision is made
on thin evidence. The list of sources grows one reviewed change at a time,
because the repository decided that "a descriptor never polls" and that
candidates are "written by an operator or not at all" (ADR 0157 decisions 4
and 5, kept by ADR 0180 decision 3). It also shrinks: a source that changes no
decision is retired. An ecosystem that only grows is a cost that only grows.

### 3.4 Additional sources the review identifies

All are lawful classes already named. None has a licence record yet [V].

| Source | Class | Decision it would change | Version |
|---|---|---|---|
| The platform's own paper books, forecasts and their scored outcomes | own operations | Which method or agent to trust | A |
| A target's bank statements and tax returns in a data room | owner-supplied | Whether stated earnings are real ([50](50-Financial-Due-Diligence.md)) | A |
| The lending agency's loan-level data release | official/public | Base rate of loan failure by industry and vintage (`R-41`, still [U]) | A |
| State business and professional-licence registries | official/public | Whether a target is in good standing and its licence transfers | A |
| Public lien filings against a business | official/public | Hidden debt and prior claims on assets | A |
| Court judgments and open cases | official/public | Litigation exposure of a target or its owner as an entity | B |
| Building and operating permits | official/public | Whether a site can keep operating after a sale | B |
| Government contract awards | official/public | Customer concentration and renewal risk | B |
| Public enforcement and inspection records | official/public | Regulatory history of a target | B |
| An owned company's ledger, orders and payroll summaries | own operations | Every operating decision in [62](62-Portfolio-Company-Operations.md) | B |
| Published market surveys of small-business sales | official/public | A sanity range for multiples (`R-12`, `R-13`, `R-14`) | A |

### 3.5 Worldwide and multilingual

Version A is one jurisdiction and one language [A], because the financing
rules this review read are those of one country (`R-58` to `R-65`). The
coverage matrix and the translation-provenance types are kept as they are. A
second jurisdiction is a Version C decision: its registries, its privacy law
and its lending rules each need their own reading (`Q-121`).

## 4. Contracts

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/data/coverage` | The coverage record: every item, its decision, class, Version and state | L1 | family and state filters in; rows and counts by state out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `data.coverage_item` | item, family, decision_ref, source_class, version, state, reviewed_at | `svc.data.catalog` | internal |

This document owns no event. A gap with a named decision becomes a
requirement, whose event is declared in [15](15-Data-Discovery.md).

## 5. Brief coverage

The first column is the brief's wording. Class is one of official/public,
licensed vendor, owner-supplied, mail alert, own operations. Every class cell
is an assumption [A] until a licence record quotes the terms, unless the row
cites a research row or a repository name. Price: "none [A]" means the
publisher is believed to charge nothing; [U] means no price is known and none
is invented. "None named" means the item stays a recorded gap.

| Directive | Decision |
|---|---|
| "Design a continuously expanding global data ecosystem." | Section 3.3: requirements expand continuously; sources enter one reviewed change at a time and leave by the kill rule |
| "Collect, normalize, process and analyze relevant information from worldwide authorized sources." | "Authorized" is the operative word: a source is authorized when a person has read its terms into a licence record. Normalizing and processing are the nine layers of [23](23-Data-Architecture.md) |
| "Identify additional economically useful data sources." | Section 3.4, eleven sources, each tied to a decision |
| "Support multilingual processing and worldwide coverage." | `KEEP` the matrix and the provenance types; `DEFER` breadth to Version C (section 3.5) |

### Financial

| Item | Lawful source class | Price | Version | Decision it informs |
|---|---|---|---|---|
| Global equities | licensed vendor (the compiled bars connector is `ambiguous` in `admission.rs`) | [U] | B | Universe and returns for paper strategies ([38](38-Backtesting.md)) |
| ETFs | licensed vendor, the same feed | [U] | B | Benchmarks for paper strategies |
| Mutual funds | official/public (fund filings, `R-23`) | none [A] | C | None named |
| Fixed income | licensed vendor for prices | [U] | C | None named |
| Government bonds | official/public (treasury auction results and yields) | none [A] | A | The risk-free rate in valuation and opportunity cost (`R-33`) |
| Corporate debt | licensed vendor | [U] | C | None named |
| Commodities | official/public agency series; licensed vendor for futures | none [A]; futures [U] | B | Input-cost exposure of a target or an owned company |
| Foreign exchange | official/public reference rates (connector compiled, source declared) | none [A] | A | Currency conversion in valuation and in the paper books |
| Digital assets | official/public exchange ticker (connector compiled, source declared) | none [A] | A | Paper strategy research only |
| Options | licensed vendor; four sources read and refused (`refusals()` in `admission.rs`) | [U] | C | None until a paper strategy needs it |
| Futures | licensed vendor | [U] | C | None named |
| Real estate | official/public county records; owner-supplied lease and appraisal | [U] | B | Property inside a deal ([55](55-Acquisition-Financing.md)) |
| Private markets | mail alert; owner-supplied | none [A] | A | Deal screening; see the next table |
| Alternative investments | licensed vendor | [U] | C | None named (`Q-13` asks whether it is designed at all) |
| Interest rates | official/public (two central-bank rate connectors compiled; the prime rate is published daily by the central bank, `R-54`) | none [A] | A | Debt service in the deal model ([55](55-Acquisition-Financing.md)) |
| Yield curves | official/public (treasury daily curve) | none [A] | A | Discount rates and the rate stress in the deal model |
| Corporate actions | licensed vendor; official/public filings | [U] | B | Correct returns in backtests |
| Earnings reports | official/public (filings, `R-23`) | none [A] | B | Public comparables; paper research |
| Regulatory filings | official/public (the filing system within `R-23`) | none [A] | A | Public comparables and industry reading in screening (`Q-120`) |
| Financial statements | owner-supplied (a target's statements and returns); official/public for listed companies | none [A] | A | Normalised earnings ([50](50-Financial-Due-Diligence.md)) |
| Institutional holdings | official/public (holdings filings, `R-23`) | none [A] | C | None named |

### Business acquisition

| Item | Lawful source class | Price | Version | Decision it informs |
|---|---|---|---|---|
| Companies for sale | mail alert; owner-supplied broker packages | none [A] | A | Which listings enter screening ([47](47-Deal-Origination.md)) |
| Business brokerage listings | mail alert from a list the owner joined; owner-supplied | none [A] | A | The same, and which brokers are worth a relationship |
| Online acquisition marketplaces | mail alert only: one marketplace forbids automated extraction (`R-21`), another's terms could not be read (`R-22`), and software reading of alerts is `R-46` | alerts none [A]; paid tiers [U] | A | Which listings enter screening (`OD-15`) |
| Investment banking opportunities | owner-supplied, received under an agreement | none [A] | B | Deals above the Version A size band |
| Corporate divestitures | official/public (issuer filings, `R-23`); owner-supplied | none [A] | C | None named |
| Business succession opportunities | official/public registries (entity age, status); own operations (the owner's outreach list) | registry fees [U] | B | A proprietary sourcing list ([48](48-Business-Discovery.md)) |
| Retiring business owners | official/public registries, as an entity-level signal only; no personal profile is built ([24](24-Data-Governance.md)) | [U] | B | The same list |
| Bankruptcy and restructuring announcements | official/public court dockets | court fees [U] | B | Distressed screening; counterparty checks |
| Distressed assets | official/public sale notices | [U] | C | None named |
| Franchise opportunities | official/public disclosure documents where a state publishes them; owner-supplied | [U] | B | Fees and terms of a franchise resale |
| Commercial real estate | official/public county records; owner-supplied | [U] | B | Property inside a deal |
| Intellectual property for sale | official/public assignment records | none [A] | C | None named |
| Software companies for sale | mail alert; owner-supplied | none [A] | A | Screening |
| Digital businesses for sale | mail alert; owner-supplied | none [A] | A | Screening |
| Manufacturing companies | mail alert; owner-supplied; official/public industry statistics | none [A] | A | Screening |
| Professional services companies | mail alert; owner-supplied | none [A] | A | Screening |
| Private equity opportunities | owner-supplied fund documents | none [A] | C | None in Version A ([66](66-Private-Equity-Fund-Investing.md)) |
| Venture capital opportunities | owner-supplied | none [A] | C | None named |
| Commercial lending programs | official/public (the lending agency's rules in its own text: `R-58` to `R-65`; its rate ceiling and fee: `R-55`, `R-56`; what a lender quotes, `R-40`, and default rates, `R-41`, are [U]) | none [A] | A | Whether a structure is eligible, and at what cost |

### Economic

| Item | Lawful source class | Price | Version | Decision it informs |
|---|---|---|---|---|
| Inflation | official/public price indices | none [A] | A | Cost and price assumptions in the deal model |
| Employment | official/public labour statistics by industry and area | none [A] | A | Wage and labour-supply assumptions for a target |
| Consumer spending | official/public | none [A] | B | Demand for a consumer-facing target |
| GDP | official/public | none [A] | B | Context only; no deal decision named |
| Industrial production | official/public | none [A] | B | Demand for a manufacturing target |
| Manufacturing | official/public (census and business patterns) | none [A] | A | Industry size and establishment counts in screening |
| Housing | official/public | none [A] | B | Demand for a home-services target |
| Credit conditions | official/public (central-bank lending surveys; lending-agency volumes) | none [A] | A | Whether financing exists at the modelled terms (`R-10` is only [A]) |
| Central bank announcements | official/public (the bank's own releases) | none [A] | A | The rate path in the deal stress test |
| Government spending | official/public contract awards | none [A] | B | Customer concentration where a target sells to government |
| Monetary policy | official/public central-bank rate series (connectors compiled) | none [A] | A | The same as interest rates |
| International trade | official/public customs statistics | none [A] | C | Tariff exposure of a target; none named |
| Currency movements | official/public reference rates (connector compiled) | none [A] | A | Conversion only; no currency view is traded |
| Economic forecasts | official/public projections; licensed vendor for consensus | none [A]; consensus [U] | B | Scenario inputs, scored against outcomes before use |

### Global

| Item | Lawful source class | Price | Version | Decision it informs |
|---|---|---|---|---|
| International news | licensed vendor: news licences restrict storage and model use [A] | [U] | C | None named; a headline changes no Version A decision |
| Geopolitical developments | official/public sanctions lists and notices | none [A] | B | Counterparty screening ([54](54-Legal-Due-Diligence.md)) |
| Elections | official/public election authorities | none [A] | C | None named |
| Regulatory developments | official/public registers and agency pages | none [A] | A | Lending-rule changes, which arrived in March and October 2026 (`R-07`, `R-01`) |
| Public policy | official/public | none [A] | B | Tax and programme changes that alter a deal model |
| Weather | official/public station observations (connector compiled, source declared) | none [A] | A | None in acquisitions; kept because it exists |
| Climate | official/public normals and hazard maps | none [A] | C | Property and insurance exposure; none named |
| Energy | official/public agency series | none [A] | B | Input cost of an energy-intensive target |
| Agriculture | official/public agency reports | none [A] | C | None named |
| Supply chains | own operations (an owned company's purchasing records); licensed vendor | [U] | B | Supplier concentration in an owned company |
| Shipping activity | licensed vendor (a placeholder connector only) | [U] | C | None named |
| Demographics | official/public census | none [A] | A | Local market size for a target |
| Transportation | official/public statistics | none [A] | C | None named |
| Commodity availability | official/public stock and production reports | none [A] | C | None named |

### Technology

| Item | Lawful source class | Price | Version | Decision it informs |
|---|---|---|---|---|
| Scientific research | official/public open-access repositories | none [A] | A | Which method the research lab tries next ([33](33-Scientific-Discovery.md)) |
| Academic publications | official/public open access; licensed vendor for journals | none [A]; journals [U] | A | The same; a finding is used only with its citation |
| Open-source projects | official/public (the code host's own interface, within its terms) | none [A] | A | Tool and dependency choices ([79](79-Technology-Intelligence.md)) |
| Software releases | official/public release notes and advisories of admitted dependencies | none [A] | A | Upgrade and patch decisions (`R-24` is the kind of event) |
| AI developments | official/public vendor documentation and price pages | none [A] | A | Model routing and tier prices ([31](31-Model-Routing.md); `R-25`, `R-26`) |
| Quantum research | official/public open-access papers | none [A] | B | Whether any method deserves a benchmark (`R-28` says not for portfolios) |
| Hardware advancements | official/public announcements | none [A] | C | None named |
| Semiconductor developments | official/public | none [A] | C | None named |
| Patent publications | official/public patent office | none [A] | C | Technology diligence on a target with patents; none named |
| Startup activity | licensed vendor | [U] | C | None named |
| Venture capital activity | licensed vendor; official/public offering notices (`R-23`) | [U] | C | None named |
| Technology adoption | official/public surveys; licensed vendor | [U] | C | None named |
| Hiring trends | official/public job-openings series; licensed vendor for postings | none [A]; postings [U] | B | Labour availability in a target's trade |

### Commercial

| Item | Lawful source class | Price | Version | Decision it informs |
|---|---|---|---|---|
| Consumer sentiment | official/public survey indices, terms unread | [U] | B | Demand scenario for a consumer-facing target |
| Product reviews | owner-supplied extracts only: review sites' terms are unread and reviews carry personal data | [U] | B | Reputation of one named target ([51](51-Commercial-Due-Diligence.md)) |
| Public social trends | none admitted (ADR 0157 decision 7) | [U] | C | None named |
| Search trends | official/public interface of a search provider, terms unread | [U] | B | Seasonality of demand in a target's area |
| E-commerce trends | official/public retail series | none [A] | B | Channel assumption for a retail or digital target |
| Product pricing | own operations (an owned company's price list); owner-supplied quotes | none [A] | B | Pricing in an owned company |
| Business formation | official/public formation series and registries | none [A]; registry fees [U] | A | New competition in a target's market |
| Business closures | official/public dissolutions and business-dynamics series | none [A]; registry fees [U] | A | Base rate of failure by industry and area |
| Corporate acquisitions | official/public filings (`R-23`); published surveys (`R-12`, `R-13`, `R-14`) | none [A] | A | A sanity range for multiples ([49](49-Business-Valuation.md)) |
| Product launches | owner-supplied; official/public announcements | none [A] | C | None named |
| Customer demand | owner-supplied (a target's customer records); own operations in B | none [A] | A | Revenue quality and concentration |
| Industry developments | official/public industry statistics; trade-association reports | none [A]; reports [U] | A | Industry size and growth in screening |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read the coverage record | L1 | |
| Propose a decision, class or Version for an item | L2 | A proposal; it grants nothing |
| Change a row's state to `admitted` or `flowing` | Set only by the procurement case | The first activation of a source is `L4`; anything paid is `L5` ([16](16-Data-Procurement.md)) |
| Add an item or a family | L3, validated by a second principal | The brief's 93 are fixed by a test |

Protected: a coverage row never authorizes collection, and nothing in this
document can spend; money is controlled in [16](16-Data-Procurement.md). The
coverage record is classified internal. If a source fails, its items show
`stale`; decisions continue on the last promoted layer and stop using an
input past its stated age ([102](102-Service-Catalog.md), data plane).

## 7. Cost and value

- **Cost drivers**: the owner's time to read terms (the scarce one), the
  build and upkeep of each connector, storage, and model tokens for
  extraction. The unit is one source-month, all in ([93](93-FinOps.md), cost
  per dataset).
- **Value hypothesis** [A]: the acquisition family, the lending rules and
  local economic series change screening and financing decisions. Market data
  beyond what is compiled changes none until a paper strategy passes
  validation.
- **Stop condition**: an item whose sources changed no decision at review
  returns to `gap` and its feeds are retired
  ([22](22-Value-of-Information.md)).

## 8. Validation

Proposed tests, named for the property:

- `the_coverage_record_holds_exactly_the_briefs_ninety_three_items`: a
  mutation that deletes one row fails it.
- `an_item_with_no_named_decision_cannot_be_marked_admitted`.
- `an_item_is_admitted_only_when_its_source_has_a_licence_record`: the test
  first asserts the fixture holds a source with no record.
- `a_stale_source_marks_every_item_it_serves_as_stale`.

Measures: share of Version A items with a named decision that have at least
one admitted source, target all 36 before Version B is discussed [A]; count of
admitted sources that changed no decision at review, target zero after each
review.

## 9. Risks and open questions

The scenarios behind these are worked through in
[97](97-Failure-Scenarios.md).

| Risk | Effect | Response |
|---|---|---|
| The list itself invites collection | Sources are added because an item is empty | The row needs a decision before a source; the kill rule removes the rest |
| A publisher believed to be free charges, or restricts model use | A source is used outside its terms | "none [A]" becomes a fact only in the licence record; unread terms mean no use |
| Alert mail may not be parsed by software | The listing channel narrows to what the owner forwards by hand | `OD-15`; the design works on owner-supplied mail alone |
| The 36 Version A items are still too many for one person to read terms for | Version A stalls on licence reading | `Q-122` asks for the first ten |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-120 | Does the securities regulator's access policy admit this platform once a declared user agent is sent, and who reads it into a licence record? The repository's attempts on 2026-09-20 were all refused before any term was read | The owner, reading the policy; then an ADR for the transport | Every item that cites `R-23` |
| Q-121 | Which jurisdiction and language does Version A cover, and which comes second? The review assumes one country and one language | Owner | Registries, lending rules and privacy handling for any second jurisdiction |
| Q-122 | Which ten official series get licence records first? | Owner, from the Version A rows above | The first economic inputs to the deal model |
