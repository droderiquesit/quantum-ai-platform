# 16 — Data Procurement

How a judged candidate becomes a running source and, later, a retired one:
steps 13 to 18 of the brief's path, the thirteen channels it lists, and every
approval on the way. Steps 1 to 12 are in [15](15-Data-Discovery.md). Feeds
are built in [21](21-Custom-Data-Feeds.md); the ledger that decides renewal is
in [22](22-Value-of-Information.md); accounts and renewals are in
[17](17-Account-Management.md).

## 1. Verdict

- **Nothing has ever been procured, and the code cannot price a source.** The
  finder's price of information is the constant zero, marked provisional, so
  every net score it computes is zero [V]. The approval record that ADR 0157
  decision 3 requires for any non-zero cost is written down and not in code
  [V]. No case, purchase request or renewal record exists.
- **A procurement case is an explicit state machine from need to renewal.**
  Class `ADD` (`svc.data.procure` in `qip-registry`, run by
  `svc.ctl.workflow`). Priority `P1` for free sources, `P2` for paid trials.
  Free sources go through the same case, so that the discipline exists before
  money does.
- **Version A buys nothing.** At the recommended budget the data envelope is
  zero, and the first paid source appears only in the 500 dollar scenario, one
  at a time ([93](93-FinOps.md), `OD-06`).
- **A purchase is the owner's act.** The platform prepares the request; the
  owner approves it, buys outside the platform and records that it was done
  ([86](86-Autonomy-Authorization.md)). Every paid source carries a named
  decision, a trial, a review date and a ceiling (`BP4-D12`). One that has not
  paid its way in 90 days is cancelled (v14.0 section 70.2).
- **Do not build**: automatic purchase or renewal; account opening by the
  platform; a second account to pass a limit; a vendor marketplace; any
  channel that needs a public listener in Version A.

## 2. What exists today

Paths are under `backend/crates/` unless they start elsewhere.

| Thing | Path | State | Note |
|---|---|---|---|
| Source cost fields | `services/qip-data-finder/src/quality.rs` (`SourceCost`) | IMPLEMENTED, TESTED | Monthly fee, per-request fee, included requests, as decimals |
| Net score of a source | `services/qip-data-finder/src/source_alpha.rs` | IMPLEMENTED, TESTED | `PRICE_OF_INFORMATION_PER_IC` is `Decimal::ZERO`, "provisional" [V] |
| Lifecycle actions | `services/qip-data-finder/src/lifecycle.rs` | IMPLEMENTED, TESTED | Promoted, Throttled, Quarantined, Retired. A quarantined source is kept, marked and not contacted |
| The gate asked again before each use | `services/qip-data-finder/src/admission.rs` (`StandingAdmission`) | IMPLEMENTED, TESTED | "It holds no cached verdict on purpose" |
| Registration kinds | `services/qip-data-finder/src/registration.rs` | IMPLEMENTED, TESTED | Keyless, self-service key, account, account with identity verification; each needs a named operator |
| A replacement for a failed source | `services/qip-data-finder/src/replacement.rs` | IMPLEMENTED, TESTED | A partial match is never returned |
| A budget that refuses a step worth less than it costs | `services/qip-ingest-fabric/src/budget.rs` | IMPLEMENTED, TESTED | Pure logic; nothing fetches |
| One reviewed change per new source | ADR 0157 decision 4 | DOCUMENTED | Connector, manifest, known-source entry, topic, egress route and licence record together |
| Approval record for a cost above zero | ADR 0157 decision 3 | DOCUMENTED | No `spend_approval` in the crate [V] |
| Outbound route for a source | `infrastructure/terraform/modules/egress-proxy` | IMPLEMENTED as configuration | Development's manifests carry it [V]. Nothing runs today, so no process has an outbound HTTPS path |
| A procurement case, a purchase request, a renewal | — | Absent | In the crates the word appears only as a source category, government procurement notices [V] |
| A webhook receiver; a file-transfer client | — | Absent | Searches of the crates find the two words only in a comment and in tests [V] |

## 3. Design

### 3.1 The case

```mermaid
stateDiagram-v2
    [*] --> Accepted: discovery hands over a candidate worth acquiring
    Accepted --> MethodChosen: step 13
    MethodChosen --> ConnectorProposed: step 14, one reviewed change
    ConnectorProposed --> IsolatedTestPassed: contract harness on recorded fixtures
    IsolatedTestPassed --> AwaitingOwner: terms to accept, an account or a payment
    IsolatedTestPassed --> Shadow: free, no account, terms already recorded
    AwaitingOwner --> Shadow: owner approved, acted outside and attested
    AwaitingOwner --> Closed: rejected or expired
    Shadow --> Live: step 15 passed for the stated period
    Shadow --> Closed: validation failed
    Live --> UnderReview: the review date, step 17
    UnderReview --> Live: paid its way
    UnderReview --> Retired: step 18
    Live --> Retired: licence withdrawn or terms changed
    Retired --> [*]
    Closed --> [*]
```

Each transition is a record on the hash chain. A case that waits on the owner
past its deadline closes; the platform does not ask again by itself.

### 3.2 Choosing the method (step 13)

The first rung that is lawful and sufficient is taken. A later rung is never
chosen because an earlier one is slower or needs the owner. Free lawful
methods come before any purchase.

| Rung | Method | Condition |
|---|---|---|
| 1 | Data already held | The internal search of [15](15-Data-Discovery.md) found it |
| 2 | The publisher's official interface or bulk file | A licence record; the publisher's rate limit in the manifest |
| 3 | A mail report or alert the publisher sends to the owner's mailbox | `OD-15` for marketplaces; no link in the mail is followed |
| 4 | A document the owner supplies | Classified at intake ([24](24-Data-Governance.md)) |
| 5 | An equivalent series from another official publisher | Its own licence record |
| 6 | Reading a given page with the governed scraper in `scripts/scraper/` | Terms read and permitting it; robots rules honoured; output is a proposal for a person |
| 7 | Rendering a page in a browser | Only where the terms allow and no interface exists; never to pass a check |
| 8 | A licensed vendor carrying the same data | An `L5` purchase; the request pack of section 3.3 |
| — | Asking the publisher for a file or a licence | A draft the owner sends, `L5` |
| — | Accepting the gap | Recorded with its estimated cost in decisions |

### 3.3 What the owner sees before a paid source

A request without all nine is not shown.

| Part | Content |
|---|---|
| Decision | The decision the source is expected to change, by identifier |
| Estimate | Expected value, all-in cost and break-even from [22](22-Value-of-Information.md) |
| Free alternatives | What was tried and why it falls short |
| Licence | Permitted uses, including model input and retention; the termination and deletion clauses |
| Trial | The period, the measurement and the pass threshold, fixed before it starts |
| Review date | No later than 90 days after the start |
| Ceiling | Per month and in total; price is [U] until a quote is read |
| Exit | How to cancel, the notice period, what happens to data already held |
| Account | In the owner's or the company's real name, one per provider, recorded by `svc.id.accounts` |

A renewal is a new request. Approval for one period is not approval for the
next.

### 3.4 By Version

| Version | Sources | Money |
|---|---|---|
| A | Official and public, alert mail, owner-supplied documents, own records | None. The case still runs, to hold the licence record and the review date |
| B | The same, plus one paid source on trial at a time | A data envelope set by the owner; each purchase `L5` |
| C | Vendor contracts, each with counsel where terms are negotiated | A procurement budget with per-source ceilings |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.data.procurement-decided.v1` | `svc.data.procure` | case id, requirement id, from state, to state, reason, approval id where one was needed | `svc.data.catalog`, `svc.acct.finops`, `svc.obs.audit` |
| `evt.data.source-registered.v1` | `svc.data.catalog` | source id, case id, licence record digest, method, classification, review date | `svc.data.ingest`, `svc.data.voi` |
| `evt.data.source-retired.v1` | `svc.data.catalog` | source id, reason, what happens to held data | `svc.data.ingest`, `svc.data.store`, `svc.id.accounts` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/data/procurements` | Cases and their state | L1 | state and source filters |
| `POST /v1/data/procurements/{id}/advance` | Move a case one step | L3 | target state and evidence links; a step that needs the owner only drafts the `L5` request |
| `GET /v1/data/sources` | Registered sources with licence, method, cost and review date | L1 | state filter |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `data.procurement_case` | id, requirement_id, candidate_id, state, method, ceiling, review_at, approval_id | `svc.data.procure` | internal |
| `data.source` | id, publisher, source_class, method, licence_digest, state, registered_at, retired_at | `svc.data.catalog` | internal |

## 5. Brief coverage

Steps 1 to 12 are decided in [15](15-Data-Discovery.md).

| Step | Decision | Level |
|---|---|---|
| Select an appropriate acquisition method | The ladder of section 3.2 | L3 |
| Develop an authorized connector | One reviewed change holding the connector, its manifest, fixtures, tests, licence record and route. An agent may propose it; it never deploys itself ([21](21-Custom-Data-Feeds.md)) | L2 to propose, L4 to activate |
| Validate incoming data | A shadow period: output lands in a shadow partition, is compared with an independent source where one exists, and no decision reads it | L3 |
| Establish an ongoing information stream | The schedule in the manifest, inside the publisher's limit; health checks; the gate asked again before each poll | L3 |
| Measure ongoing contribution | The ledger of [22](22-Value-of-Information.md): decisions touched and changed, all-in cost, at each review date | L1 |
| Retire low-value sources | A free source stops polling and is marked retired with its reason. A paid one gets a cancellation drafted for the owner. Credentials are revoked and held data follows the licence | L3 to stop, L5 to cancel |

| Channel | Verdict | Version | Exists today |
|---|---|---|---|
| Official APIs | ADOPT, behind a licence record | A | The connector kit, for interfaces that return JSON |
| Authorized webhooks | DEFER: a webhook needs a public listener, and Version A has none | B | No receiver [V] |
| Licensed market feeds | HOLD until a paper strategy passes validation and an estimate justifies it | C | "No licensed feed is subscribed to in this build" |
| Public datasets | ADOPT | A | The manifest has a file protocol; no CSV or Parquet reader in the ingestion crates [V] |
| RSS | ADOPT where the terms allow | A | A descriptor value only; no reader [V] |
| Permitted web crawling | HOLD: the platform has no crawler by decision (ADR 0157 decision 5) | — | Frontier logic exists as pure code and stays unused |
| Permitted website extraction | TRIAL, as an operator's tool on given pages | A | The governed scraper in `scripts/scraper/` |
| Permitted browser automation | TRIAL only where terms allow and no interface exists ([100](100-Technology-Selection.md)); no subject identified yet | A B | Installed for interface tests only |
| Public document extraction | TRIAL: "Document extraction with reconciliation" ([100](100-Technology-Selection.md)) | A | No document reader in the ingestion crates [V] |
| Streaming data | HOLD for new domains; kept for the paper cycle | C | Envelope, transports and a depth adapter |
| Government data portals | ADOPT | A | Three declared sources are public bodies' own interfaces: two central banks and a weather service |
| Commercial services | Case by case, each an `L5` purchase | B | None |
| Authorized email reports | ADOPT: "Inbound mail as a feed" ([100](100-Technology-Selection.md)) | A | None [V]; designed in [21](21-Custom-Data-Feeds.md) |

| Directive | Decision |
|---|---|
| "Where an API does not exist, evaluate permitted extraction or other legitimate methods of obtaining equivalent data." | Rungs 3 to 8 of the ladder, then asking the publisher, or accepting the gap. An equivalent official series is preferred to extraction, and both to a purchase |
| "Develop custom feeds when authorized and economically justified." | "Authorized" is the licence record and the `L4` activation; "justified" is the estimate before and the review after |

## 6. Controls and authorization

| Action | Level | Who authorizes |
|---|---|---|
| Read cases, sources, costs | L1 | Nobody |
| A sample or a free trial that needs no account and no acceptance of terms | L2 | The discovery budget |
| Advance a case through method, proposal and isolated test; pause or retire a free source | L3 | A pre-approved class, validated by a second principal |
| First activation of a connector to a new outside source | L4 | The judge and the challenge record; the owner is notified |
| Accept terms, open an account, pay, renew, raise a ceiling, send a cancellation or a request to a publisher | L5 | The owner, each time; the owner acts and attests |

- **Protected**: the platform never defeats a check meant to keep automation
  out, never invents an identity, and never opens a second account to get
  round a limit. Registration always names a real operator.
- **Financial controls**: a ceiling on every case; the data envelope of
  [93](93-FinOps.md); author, challenger and authorizer are three principals;
  a renewal notice (`evt.acct.renewal-due.v1`, declared in 93) opens a review
  and never a payment.
- **Credentials** are held by `svc.id.secrets`; a connector receives the use
  of a credential, not its value ([20](20-Secrets-Management.md)).
- **Classification**: cases and sources are internal; a quote or contract a
  vendor sends under terms is confidential ([24](24-Data-Governance.md)).
- **On failure**: a case that cannot reach the authority kernel stops. A
  source whose licence can no longer be confirmed is paused, not polled.

## 7. Cost and value

- **Unit**: one source-month, all in: fee, connector upkeep, storage, model
  tokens for extraction and the owner's minutes.
- **Drivers**: fees are [U] for every vendor; no price is assumed. Upkeep
  grows with the number of live feeds, so a feed is switched on only for a
  named decision ([22](22-Value-of-Information.md)).
- **Value hypothesis**: the case costs little for a free source and prevents
  the expensive mistake for a paid one: a subscription nobody reviews.
- **Stop condition**: the 90-day rule. No decision changed by the review
  date means retirement.

## 8. Validation

Proposed tests:

- `a_case_cannot_reach_live_without_a_licence_record_and_an_isolated_test`.
- `a_paid_step_drafts_an_owner_request_and_moves_nothing`: the test first
  asserts the case carries a cost above zero.
- `an_approval_for_one_period_does_not_renew_the_next`: a mutation that
  reuses the approval id must fail it.
- `a_source_past_its_review_date_with_no_review_is_paused`.
- `retiring_a_source_revokes_its_credential_and_stops_its_schedule`.
- `a_second_account_at_one_provider_is_refused`.

Measures: paid sources without a review date (threshold: none); days a case
waits on the owner (reported); sources live past a failed review (threshold:
none).

## 9. Risks and open questions

The scenarios are in [97](97-Failure-Scenarios.md).

| Risk | Effect | Response |
|---|---|---|
| A free trial converts to a paid plan by itself | An unapproved cost | A trial that takes a payment method is `L5` from the start; the renewal date is recorded before the trial begins |
| Terms accepted by a click bind the owner | A binding agreement made without reading | Acceptance is always the owner's act; the licence record quotes the clause first |
| The case machine is heavier than the free sources need | Version A slows | Free sources skip `AwaitingOwner`; the case is six records |
| A vendor's terms forbid model input or retention | Data bought and unusable | The licence part of the request pack checks both before the request is shown |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-125 | What is the data ceiling per source and per month, and is a free trial that needs an account always `L5`? The code offers no automated registration; v14.0 section 70.2 lets the system sign up where a provider's terms allow an automated agent | Owner | The first paid trial; the grant for `L2` trials |
| Q-126 | Who is the second reader of a licence record when the owner is the first? | Owner; counsel for negotiated terms | Recording any verdict as "permitted" at `L3` |
| Q-127 | What form does the approval record of ADR 0157 decision 3 take: the signed request of [86](86-Autonomy-Authorization.md), or a committed file as that ADR describes? | Owner, by ADR | The first source with a cost above zero |
