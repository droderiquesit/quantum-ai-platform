# 48 — Business Discovery

Where candidate businesses come from, which the platform may read and how,
and the criteria that decide what is worth a second look. The strategy
behind the channels is in [47](47-Deal-Origination.md); the funnel a
discovered business enters is in [46](46-Business-Acquisition-Engine.md).

## 1. Verdict

- **Discovery is a licensing question before it is a technical one.** Of the
  marketplaces the brief names, one was confirmed to forbid automated
  extraction (`R-21`), the terms of two could not be read (`R-22`), and the
  rest were not read at all. The platform therefore collects from none of
  them. Class `ADD`, priority `P1`.
- **The lawful channel is the one the marketplaces themselves offer: saved
  searches that send mail to the account holder.** The owner subscribes; the
  mail arrives in a mailbox the owner controls; the platform parses it.
  Whether a marketplace's terms allow software to read that mail is still
  the owner's to confirm, per marketplace (`OD-15`, `R-46`).
- **Public registries are the under-used source.** Regulatory filings within
  their access rule (`R-23`), business registries, court notices and
  government auction notices are lawful, free and structured.
- **A confirmed listing and a speculative candidate are different record
  types.** The second can never be shown as "for sale".
- **Nobody is contacted.** Discovery ends at a record. The platform does not
  contact owners, brokers, investors or lenders without appropriate
  authorization, and in Version A it has no means to.

## 2. What exists today

| Thing | Path | State | Use here |
|---|---|---|---|
| A source catalogue where a source enters only as a committed licence record that quotes its terms | `backend/crates/services/qip-data-finder`, ADR 0157 | IMPLEMENTED, TESTED | Every channel below becomes such a record or is not used |
| A governed scraper with a per-host policy | `scripts/scraper/` | Present | Not used for marketplaces; usable only where terms allow |
| Ingestion with a universal envelope, deduplication and gap detection | `backend/crates/services/qip-streaming`, `qip-ingest-fabric` | IMPLEMENTED, TESTED | The listing lane is a new arm |
| A regulatory-filings connector | `backend/crates/services/qip-market-ingestion` | IMPLEMENTED, TESTED | Public company disclosures and divestitures |
| A mailbox reader, a listing parser, a criteria profile | — | Absent | |

## 3. Design

```mermaid
flowchart TB
    subgraph OWNERSIDE["The owner's side"]
        ACC["Accounts the owner holds on marketplaces"]
        SS["Saved searches set by the owner"]
        BR["Brokers the owner knows"]
    end
    ACC --> SS
    SS -->|"alert mail"| MB["A mailbox the owner controls: svc.id.mail, read-only"]
    BR -->|"mail, documents"| MB
    REG["Public registries, filings, court and auction notices"] --> ING["svc.data.ingest"]
    MB --> PARSE["Listing parser: typed fields, the mail kept as raw evidence"]
    PARSE --> RES["Entity resolution: one company, many listings"]
    ING --> CAND["Candidate builder: lawful public signals only"]
    RES --> L["Confirmed listing"]
    CAND --> C["Speculative candidate"]
    L --> SCR["svc.acq.screening"]
    C --> SCR
    C -.->|"never shown as for sale"| NOTE["Labelled: not known to be for sale"]
    SCR --> PIPE["svc.acq.pipeline"]
```

How a listing is handled:

1. **The mail is evidence.** The raw message is stored unchanged in the raw
   layer with its headers. Every parsed field points back to it.
2. **Parsing is typed and checked.** Price, revenue, earnings, location and
   sector are extracted into typed fields. A field the parser is unsure of
   is unknown, not guessed. Mail content is untrusted input: it passes the
   guard before any model sees it ([89](89-Security-Architecture.md)).
3. **Links in the mail are not followed by software** unless that site has a
   licence record that permits it. The owner can open a link; the platform
   records what the owner then uploads.
4. **One company, many listings.** The same business appears through several
   brokers and at several prices over time. Entity resolution joins them,
   and the price history is itself a signal.

How a candidate is built: from public facts only, such as a company's age,
filings that show an ageing owner or a parent divesting a unit, a court
notice, or a registry change. A candidate carries the signals that produced
it and the label "not known to be for sale". Turning a candidate into a
conversation is the owner's act.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.listing-received.v1` | `svc.acq.sourcing` | listing id, channel, raw object reference, parsed fields with confidence, company id if resolved | `svc.acq.screening` |
| `evt.acq.listing-changed.v1` | `svc.acq.sourcing` | listing id, field, old, new | `svc.acq.pipeline` |
| `evt.acq.candidate-identified.v1` | `svc.acq.sourcing` | candidate id, company id, signals with sources, label | `svc.acq.screening` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/listings` | Confirmed listings | L1 | channel, criteria and date filters |
| `GET /v1/acq/candidates` | Speculative candidates, labelled | L1 | signal filters |
| `GET /v1/acq/channels` | Channels with their licence status and yield | L1 | — |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.listing` | id, channel_id, raw_ref, company_id, asking_price, stated_revenue, stated_earnings, first_seen, last_seen | `svc.acq.sourcing` | internal |
| `acq.candidate` | id, company_id, signals, label, created_at | `svc.acq.sourcing` | internal |
| `acq.channel` | id, name, kind, licence_record_ref, status, owner_account_ref | `svc.acq.sourcing` | internal |

## 5. Brief coverage

### 5.1 The sources the brief names

`Terms` is what this review knows: read, not readable, or not read. `How`
is the only way the platform would receive anything. No row is "collect
from the site".

| Source | Terms | How the platform may receive it | Version |
|---|---|---|---|
| BizBuySell | Not readable in this review (`R-22`) | Alert mail to the owner, after the owner reads the terms | A |
| BizQuest | Not read | The same | A |
| BusinessesForSale | Not read | The same | A |
| Acquire.com | Terms page not found (`R-22`) | The owner's account and its notifications, after the terms are read | A |
| Flippa | Forbid scraping and automated extraction without written consent (`R-21`) | Alert mail only if the terms allow it (`R-46`); otherwise the owner reads it | A |
| Empire Flippers | Not read | Alert mail to the owner | A |
| FE International | Not read | The broker's mailing list | A |
| Website Closers | Not read | The broker's mailing list | A |
| Quiet Light | Not read | The broker's mailing list | A |
| Axial | Not read | Membership by the owner; a network for larger deals | B |
| DealStream | Not read | Alert mail to the owner | A |
| Business broker websites | Vary; each needs its own record | Mail from brokers the owner knows | A |
| Investment bank opportunities | Shared under confidentiality | Documents the owner receives; classified confidential at intake | B |
| Public company disclosures | Access rule read (`R-23`) | The official filing system, within its rate rule and with a declared agent | A |
| Corporate divestitures | The same filings | Extraction of disposal announcements from filings | A |
| Authorized private market databases | Paid, by licence | A subscription, only after a value-of-information trial ([22](22-Value-of-Information.md)) | B |
| Franchise marketplaces | Not read | Alert mail; franchise disclosure documents are public in some states [A] | B |
| Commercial real estate marketplaces | Not read | Out of scope unless property is part of a business purchase | Deferred |
| Bankruptcy sale announcements | Court records are public; access terms and fees not read | Official court notices | B |
| Government auctions | Public | Official auction notices | B |
| Authorized business listing feeds | By agreement with a provider | An official feed where one is offered and licensed | B |

Additional legitimate sources this review evaluated and proposes, each to
enter only with a licence record: state and national business registries;
the lending agency's published loan data (`R-41`); professional licence
registers; public notices of large layoffs; trade association directories;
and inbound introductions from accountants and lawyers the owner knows. All
are [A] until their terms are read.

### 5.2 Listed and off-market, confirmed and speculative

The brief asks for discovery of both listed and potential off-market
opportunities using lawful public information, and for confirmed businesses
for sale to be distinguished from speculative acquisition candidates. The
two record types of section 3 hold that distinction in the schema. A
candidate cannot enter stage `Engaged` in
[46](46-Business-Acquisition-Engine.md) without an attested contact by the
owner.

### 5.3 The sectors to prioritize first

The sixteen the brief names form the first criteria profile. `Why it may
suit` and `Watch for` are general reasoning [A], to be replaced by the
funnel's own evidence.

| Sector | Why it may suit this owner | Watch for |
|---|---|---|
| IT managed services | Recurring contracts; the owner knows the work | Customer concentration; technician dependence |
| Cloud consulting | Skills overlap with the platform | Project revenue, not recurring; key people |
| Software development | The same | Revenue walks out with the staff |
| SaaS | Recurring revenue; software margins | Churn; valuations above what debt can carry |
| Cybersecurity services | Demand; recurring monitoring | Liability; certification |
| Data analytics | Close to the platform's own capability | Project revenue |
| Artificial intelligence services | The same | A market that reprices fast |
| Technology consulting | Low capital needs | Owner is the brand |
| Business process outsourcing | Automation headroom | Thin margins; labour law |
| Infrastructure management | Recurring contracts | Contractual service penalties |
| IT staffing | Scales with people | Thin margins; working capital for payroll |
| Digital businesses | Can be run remotely | Platform dependence; traffic that vanishes |
| Subscription businesses | Predictable cash flow | Churn hidden by growth |
| Remote service companies | No premises | Culture and control |
| Recurring revenue businesses | What a lender wants to see | Contract terms that allow exit on a change of owner |
| Businesses that could benefit from AI automation | The platform's possible edge | Savings counted before they are proved |

Opportunities in other industries are included when the economic case is
compelling: the profile is a set of weights, not a wall, and a case from
outside it reaches the owner if it passes every hard screen and ranks in
the top of the soft ones.

**One question more for every company, from the first review:** would its
customers still pay if a capable AI agent cost them 200 dollars a month?
Several of the sixteen are what such an agent shrinks first, such as staffing,
basic software work and outsourced paperwork. A trade with physical work,
permits or routes answers it better.

### 5.4 Configurable acquisition criteria

Each criterion is a field on a criteria profile. `Source of the value` says
how early it is known.

| Criterion | Source of the value | Known at |
|---|---|---|
| Geography | The listing | Seen |
| Industry | The listing; classified to a standard code | Seen |
| Asking price | The listing | Seen |
| Revenue | Seller-reported in the listing; verified later | Seen, then diligence |
| EBITDA | Seller-reported; recomputed from statements | Modelled, then diligence |
| Seller discretionary earnings | Seller-reported; add-backs verified later | Seen, then diligence |
| Free cash flow | Computed from statements | Diligence |
| Recurring revenue | Stated; verified from contracts | Diligence |
| Growth | Stated; verified from period statements | Diligence |
| Profit margins | Computed | Modelled |
| Employee count | The listing; registry data | Seen |
| Management structure | The listing; conversations | Engaged |
| Customer concentration | Sometimes stated; verified from a customer list | Diligence |
| Owner involvement | The listing | Seen |
| Remote operation | The listing | Seen |
| Financing availability | Computed by the financing engine, including whether the programme waives its fee for this trade or address (`R-56`) | Modelled |
| Seller financing | The listing | Seen |
| Automation opportunities | An assessment against the process inventory | Diligence |
| Technology compatibility | An assessment | Diligence |

### 5.5 Two standing profiles

| Profile | Definition | Consequence |
|---|---|---|
| Owner-operated | The first profile: priced within reach of the owner's capital and a programme loan (`OD-04`) | Table 2 of [55](55-Acquisition-Financing.md) governs |
| Ten million and above | The dedicated search profile for companies generating $10 million or more in annual revenue | A sponsored structure; table 6 of [55](55-Acquisition-Financing.md); far fewer lawful listing channels, mostly intermediaries |

The second profile does not exclude smaller companies that could provide
strategic acquisition or consolidation opportunities: a small company in the
same sector as a pursued larger one is flagged as a possible add-on
([65](65-Roll-Up-Strategies.md)).

**The size to start with** [A], from the first review, until the owner answers
`OD-04`: revenue of 0.5 to 3 million dollars, and verified earnings of 150,000
to 750,000 after a manager is paid. The median business is too small for it on
purpose. It earns 155,921 dollars before anyone is paid, and it cannot carry
its own loan ([55](55-Acquisition-Financing.md)).

## 6. Controls and authorization

| Act | Level |
|---|---|
| Parse mail already in the owner's mailbox; read official public sources within their rules | L1 |
| Add a channel | L3 once its licence record exists; the record itself is reviewed by the owner |
| Create a marketplace account; subscribe to a paid source | L5: the owner |
| Contact anyone | L5: the owner |

The platform never creates an account, never presents itself as a person,
never defeats a measure meant to keep automation out, and never opens a
second account to get round a limit.

## 7. Cost and value

Mail parsing costs a small-tier model call per listing at most. Public
registries cost nothing but engineering. The measure of value is per
channel: listings received, share that pass the hard screens, share the
owner pursued. A channel that yields nothing in a quarter is switched off
and its licence record marked dormant.

## 8. Validation

- `a_listing_field_the_parser_is_unsure_of_is_unknown_not_guessed`,
  `a_candidate_is_always_labelled_not_known_to_be_for_sale`,
  `a_link_in_a_mail_is_not_fetched_without_a_licence_record_for_its_host`,
  `the_same_business_from_two_brokers_is_one_company`,
  `a_channel_without_a_licence_record_cannot_emit_a_listing`.
- A labelled sample of alert mails, kept as a private test set, measures
  the parser's field accuracy before it is trusted.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A marketplace's terms forbid parsing its mail | The main channel closes for that marketplace | The owner reads the mail; the platform takes typed entry or an upload |
| Listings are advertising | Stated earnings are optimistic | Everything from a listing is seller-reported until verified |
| A hostile mail carries instructions for a model | Injection | The guard; mail is data, never instruction |
| Candidate lists look like surveillance of people | Reputational and legal exposure | Business facts from public records only; nothing personal is collected |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-36 | For each marketplace the owner uses: do its terms allow software to read alert mail sent to the account holder (`R-46`)? | Owner (`OD-15`) | Phase 3 |
| Q-37 | Which mailbox receives the alerts, and is it dedicated to this purpose? | Owner ([18](18-Email-Management.md)) | Phase 3 |
| Q-38 | Which geography does the first profile cover? | Owner (`OD-05`) | Phase 3 |
