# 47 — Deal Origination

How a search for a business is run as a project: the thesis that directs
it, the channels that feed it, and the line between what software prepares
and what the owner does. The sources themselves are in
[48](48-Business-Discovery.md); the funnel is in
[46](46-Business-Acquisition-Engine.md).

## 1. Verdict

- **Origination is the owner's relationships, organized by software. It is
  not software replacing them.** The platform cannot contact anyone, and
  the design does not try to work around that. Class `ADD`, priority `P1`
  for the thesis and the register, `P2` for everything else.
- **A written thesis comes before any channel.** Without one, origination
  is browsing listings. The platform holds one active thesis at a time and
  records what would falsify it.
- **A search fails about as often as it succeeds.** About 58% of funded
  searchers ever acquire a company, 48% in a recent cohort (`R-16`,
  `R-17`), and closing a deal of two to five million dollars takes eleven
  and a half months on average (`R-14`). The plan budgets for the search
  ending with nothing bought, and says in advance when that is.
- **Whether "off-market" flow exists for a first-time buyer is unknown to
  this review.** No source was found either way. The funnel measures it per
  channel instead of assuming it.
- **Every draft the platform writes is true.** It names the owner as the
  buyer, claims no financing that is not in hand, and invents no person.

## 2. What exists today

No sourcing exists: no channel, no thesis, no pipeline. One piece of outreach
does, in the right shape. `backend/crates/services/qip-agency/src/outbox.rs`
can append a draft to an internal log and nothing else; publishing and
outreach stay refused (ADR 0114, Amendment 1) [V]. `KEEP`.

Reused: entity resolution and the knowledge
graph for companies and people
(`backend/crates/services/qip-entity-resolution`, `qip-world-model`); the
evidence record (`backend/crates/libs/qip-evidence`); the investment
agents' rule that whoever proposes cannot approve
(`backend/crates/agents/qip-investment-agents`).

## 3. Design

### 3.1 The loop

```mermaid
flowchart TB
    T["Thesis: sector, size, geography, why this owner, what would falsify it"] --> CH["Channels, each with a licence record"]
    CH --> IN["Listings and candidates"]
    IN --> F["Funnel: screens, model, memo"]
    F --> OW["Owner reads a capped number of memos"]
    OW --> ACT["Owner's conversations, outside the platform"]
    ACT -->|"attested"| REG["Relationship register"]
    REG --> LEARN["What was learned: prices, reasons, objections"]
    F --> LEARN
    LEARN --> T
    LEARN --> SC["Channel scorecard: keep, change or switch off"]
    SC --> CH
```

### 3.2 The thesis

A thesis is a record, not a paragraph. Its fields: sector and why; size
band and how it would be financed; geography; why this owner would run it
better than the seller's alternatives; whether others like it come up for
sale in the same trade, because a later purchase there is easier to finance
([65](65-Roll-Up-Strategies.md)); the three observations that would falsify
it; the date it is next reviewed. A thesis that survives two
quarters without a single case reaching the owner is retired, and a new
one is argued.

### 3.3 The channels, by who does the work

| Channel | The owner does | The platform does | Version |
|---|---|---|---|
| Marketplace alerts | Opens accounts; sets saved searches; reads the terms | Parses the mail; deduplicates; screens | A |
| Brokers' lists | Joins lists; talks to brokers | Parses mail; keeps the register; prepares questions | A |
| Public signals | Decides whether to approach a candidate | Builds labelled candidate lists from public records | A |
| The owner's own network: accountants, lawyers, bankers, peers | Everything that involves a person | Keeps the register; drafts a one-page description of what is sought | A |
| Intermediaries for larger deals | Applies for membership; signs their agreements | Prepares the buyer profile | B |

### 3.4 Drafts and the boundary

The platform prepares; the owner sends, from the owner's own mailbox.

| Draft | Rules it must satisfy |
|---|---|
| A buyer profile | True in every statement; states what financing is and is not arranged |
| A first enquiry to a broker about a listing | Refers to the listing; asks only what the listing omits |
| A note to a candidate that is not known to be for sale | Written only when the owner asks for it; says how the business was found; carries a way to decline further contact |
| A question list for a seller | Ranked by how much each answer would move the value ([49](49-Business-Valuation.md)) |

No draft is sent by software. No draft is generated in bulk: one draft is
one request by the owner for one counterparty.

### 3.5 The relationship register

`svc.acq.relationships` records each counterparty the owner deals with: who
they are, in what role, how the owner came to know them, whether they have
asked not to be contacted, and a log of contacts the owner attests or
forwards. It holds business contact details only, classified confidential,
with a retention period. It is the same register lenders and investors
enter in [56](56-Lender-Discovery.md) and
[57](57-Investor-Discovery.md).

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.thesis-updated.v1` | `svc.acq.sourcing` | thesis id, version, change, reason, next review | `svc.acq.screening`, the command center |
| `evt.acq.outreach-drafted.v1` | `svc.acq.relationships` | draft id, counterparty id, kind, facts relied on | The approvals inbox |
| `evt.acq.contact-attested.v1` | `svc.acq.relationships` | counterparty id, deal id, date, channel, summary, attested by | `svc.acq.pipeline` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/theses` | The active thesis and its history | L1 | — |
| `PUT /v1/acq/theses/{id}` | Revise the thesis | The owner; the platform proposes at L2 | fields, reason |
| `POST /v1/acq/outreach-drafts` | Prepare one draft for one counterparty | L2, on the owner's request | counterparty, kind, deal |
| `GET /v1/acq/counterparties` | The register | L1 | role filter |
| `POST /v1/acq/contacts` | Record a contact the owner made | L5 attestation | counterparty, date, summary |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.thesis` | id, version, fields, falsifiers, review_at, status | `svc.acq.sourcing` | internal |
| `acq.counterparty` | id, role, organization, business_contact, source, do_not_contact, retain_until | `svc.acq.relationships` | confidential |
| `acq.contact_log` | id, counterparty_id, deal_id, at, channel, summary, attested_by | `svc.acq.relationships` | confidential |
| `acq.outreach_draft` | id, counterparty_id, kind, body_ref, facts, status | `svc.acq.relationships` | confidential |

## 5. Brief coverage

| The brief asks | Where |
|---|---|
| Autonomous business discovery across named sources | [48](48-Business-Discovery.md) section 5.1 |
| Discover both listed and potential off-market opportunities using lawful public information | Section 3.3, rows one to three; [48](48-Business-Discovery.md) section 5.2 |
| Distinguish confirmed businesses for sale from speculative acquisition candidates | Two record types in [48](48-Business-Discovery.md); the third draft kind above exists only for candidates |
| Do not contact owners, brokers, investors or lenders without appropriate authorization | Section 3.4: every contact is the owner's, and is recorded by attestation |
| Initial priority sectors and configurable criteria | The thesis selects among the profiles of [48](48-Business-Discovery.md) |
| A dedicated profile for companies of ten million dollars and above | A second thesis, pursued only with partners (`OD-14`); row five of section 3.3 |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Propose a thesis; build candidate lists; prepare one draft on request | L2 |
| Adopt a thesis | The owner |
| Send anything; join a network; sign an intermediary's agreement | L5 |
| Record a contact | L5, by attestation |

The service has no mail-sending capability. A do-not-contact flag is
permanent until the counterparty lifts it, and no draft can be prepared for
a flagged counterparty.

## 7. Cost and value

Near zero to run. The cost is the owner's hours, which the weekly digest
caps (`Q-34`). The scorecard reports, per channel: listings received,
share passing the hard screens, memos produced, conversations the owner
chose to have, and owner-hours consumed. Stop condition for the whole
search: a date and a spend the owner sets in advance (`Q-47`), after which
the search ends or the thesis is replaced.

## 8. Validation

- `a_draft_cannot_be_prepared_for_a_do_not_contact_counterparty`,
  `one_draft_request_yields_exactly_one_draft`,
  `the_relationships_service_links_no_mail_sending_capability`,
  `a_thesis_without_falsifiers_cannot_be_adopted`,
  `a_contact_enters_the_log_only_by_owner_attestation`.
- Each quarter the thesis's falsifiers are checked against what the funnel
  saw, by the challenger.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The search becomes the hobby | Years of activity, nothing bought, no decision to stop | The stop date and spend, set in advance |
| Drafts that overstate the buyer | Reputational harm; possible misrepresentation | The truth rules of section 3.4; the challenger reads every draft kind's template |
| Personal data about owners of candidate businesses | Privacy exposure | Business facts only; no personal profile is built |
| A thesis chosen because listings are plentiful | A crowded, overpriced segment | The thesis states why this owner, not why this market |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-47 | On what date, and after what spend, does the owner want the search stopped if nothing has been bought? | Owner | Phase 3 |
| Q-48 | Whom does the owner already know: brokers, accountants, lawyers, bankers, operators in the target sectors? | Owner | Phase 3 |
