# 21 — Custom Data Feeds

How a feed is proposed, tested, run, watched, repaired and retired, and why
inbound mail is the listing channel. Which sources deserve a feed is decided
in [15](15-Data-Discovery.md) and [16](16-Data-Procurement.md); mailboxes are
in [18](18-Email-Management.md); credentials in
[20](20-Secrets-Management.md); where the output lands in
[23](23-Data-Architecture.md).

## 1. Verdict

- **A real connector kit exists for one shape of feed.** It has a manifest,
  validation, deduplication, quarantine, rate limiting, backoff, checkpoints,
  a heartbeat, an emulator with recorded failures and a contract harness.
  Seven connectors use it; all poll JSON over HTTP, and "All seven are
  unreachable in this build" [V]. For the brief's other formats there are
  descriptors and no readers: no GraphQL, webhook receiver, RSS, CSV, XML,
  Parquet, PDF or mail intake in an ingestion crate [V]. The development guide
  the kit cites does not exist [V].
- **"Autonomous connector development" stops at a proposal.** ADR 0157
  decision 4, ADR 0180 decision 3 and ADR 0184 decided that no adapter is
  generated or loaded from a registration: "A proposal, never an adapter".
  This design keeps that. An agent may write a connector as a change request;
  it is tested in isolation; its first activation is `L4`. It never deploys
  itself.
- **Tool verdicts are those of [100](100-Technology-Selection.md),
  unchanged**: custom typed connectors `ADOPT`; inbound mail as a feed
  `ADOPT`; Playwright `TRIAL` only where the terms allow; Scrapy, Crawlee,
  Airbyte and Apache NiFi `HOLD`; dlt `ASSESS`.
- **Class** `KEEP` for the kit and every connector in it; `ADD` for three Version A
  lanes: alert mail, owner-supplied documents (`svc.data.documents`, a lane in
  `qip-ingest-fabric`, not a new crate) and public files. Priority `P1`.
- **Repair is a closed list.** Five repairs are pre-approved at `L3`.
  Anything that changes where a feed reads, what a field means or how it
  signs in is `L4`.
- **Do not build**: a crawling framework, a connector platform, a browser
  farm, a repair that rewrites a mapping unreviewed, or a connector that
  signs in as a person.

## 2. What exists today

Paths are under `backend/crates/` unless they start elsewhere.

| Thing | Path | State | Note |
|---|---|---|---|
| Connector kit | `services/qip-market-ingestion/src/connector/` | IMPLEMENTED, TESTED | Seventeen source files, from `manifest.rs` to `harness.rs` [V] |
| Manifest | `connector/manifest.rs` | IMPLEMENTED, TESTED | Protocols Rest, WebSocket, Poll, File; poll interval, freshness bound, publication delay; a credential by reference name only |
| Emulator and contract harness | `connector/emulator.rs`, `harness.rs` | IMPLEMENTED, TESTED | Recorded answers include a rate-limit refusal, a server error that clears, a body that is not JSON, a page missing a required field and the same page served twice |
| Validation and quarantine | `connector/validate.rs`, `quarantine.rs` | IMPLEMENTED, TESTED | An added field is ignored; a removed or retyped one quarantines the record; the quarantine is bounded |
| Untrusted body | `connector/envelope.rs` | IMPLEMENTED, TESTED | A raw body is readable only through validation |
| Seven connectors | `services/qip-market-ingestion/src/connectors/` | IMPLEMENTED, TESTED on fixtures | No licensed feed; two refused by the licensing gate |
| Drift classes; windowed health | `services/qip-data-finder/src/schema.rs`, `health.rs` | IMPLEMENTED, TESTED | Stable, Additive, Breaking, Silent. Health has no ambient clock, so it can be replayed |
| Descriptors of other mechanisms and formats | `services/qip-data-finder/src/endpoint.rs` | IMPLEMENTED | Feed, bulk file, HTML page, multicast; CSV, JSON, Parquet, XML, fixed width. Names only: no reader stands behind them [V] |
| Adapter proposal tool | `apps/qip-cli/src/adapter_proposals.rs` | IMPLEMENTED, TESTED | Prints a plan for a person; writes nothing |
| A sandbox stage for a new source | `services/qip-data-finder/tests/sandbox_lifecycle.rs` | Absent, pinned by a test | "**That behaviour does not exist.**" |
| Connector development guide | `docs/data-sources/connector-development.md` | Absent | Cited at `connector/mod.rs` and `manifest.rs`; the folder does not exist [V] |
| The governed scraper | `scripts/scraper/` | IMPLEMENTED | Reads given addresses, follows no link, writes proposals. Its README lists what is unverified: no live page fetched, tests not run in CI |
| Browser automation | `frontend/portal/package.json` | Installed | For interface tests only |

Document [100](100-Technology-Selection.md) places typed connectors in three
crates. Today every connector is in `qip-market-ingestion`; the other two hold
decision logic and, by their own module documentation, open no sockets.

## 3. Design

### 3.1 The life of a feed

```mermaid
stateDiagram-v2
    [*] --> Proposed: a change request with manifest, code, fixtures and tests
    Proposed --> Isolated: built, runs only against the emulator
    Isolated --> Shadow: contract report clean and the L4 activation recorded
    Shadow --> Live: output matched expectations for the stated period
    Live --> Degraded: a health check fails
    Degraded --> Live: a pre-approved repair, validated
    Degraded --> Paused: repair outside the class, or the check keeps failing
    Paused --> Live: reviewed fix and a clean harness run
    Live --> Quarantined: content judged hostile, or the licence in doubt
    Quarantined --> Paused: a person has read the evidence
    Paused --> Retired: no decision needs it, or the terms forbid it
    Retired --> [*]
```

`Isolated` is the brief's "test in isolation": the connector runs against
recorded fixtures with no route to the outside. `Shadow` reads the real source
and writes only to a shadow partition that no decision reads.

### 3.2 Health checks

| Check | Signal | Exists today | On failure |
|---|---|---|---|
| Heartbeat | No record inside the manifest's freshness bound; silent is told from stale | `connector/heartbeat.rs` | Degraded |
| Schema | A removed or retyped field; a change of meaning with the same shape | `validate.rs`, `schema.rs` | Records quarantined; a breaking change pauses the feed |
| Completeness and parsing | Share of required fields present and of records parsed | `SourceQuality` | Degraded below the manifest threshold |
| Duplicates | Duplicate rate over the window | `connector/dedup.rs` | Reported; a rising rate degrades |
| Publisher's limit | Rate-limit answers; backoff exhausted | `ratelimit.rs`, `backoff.rs` | Slow down inside the manifest; never a second identity |
| Credential | An authentication failure | A reference name in the manifest | Paused; a rotation request, not a retry storm |
| Value sanity | A value outside its declared range, or against an independent source | `qip-web-trust` corroboration | Quarantined, never corrected in place |
| Licence | The gate asked again before each poll | `StandingAdmission` | Paused at once |

### 3.3 The pre-approved repair class

| Repair (`L3`) | Why it is safe | Way back |
|---|---|---|
| Retry and backoff inside the manifest's bounds | The bounds were reviewed | It stops by itself |
| Refetch a window after an outage, from the checkpoint | The checkpoint refuses another source's cursor; duplicates are dropped by fingerprint | Discard the window |
| Accept an additive field | It is ignored until a reviewed change maps it | Nothing to undo |
| Resume a paused feed after its check and a harness run pass | No code changed | Pause again |
| Roll back to the previous released connector version | That version was already reviewed | Roll forward |

Each is validated by a principal other than the one that repaired, using the
contract harness. Outside the class, and therefore `L4`: a new address or
interface version, a changed mapping, unit or identifier, a new way to sign
in, a higher polling rate, a new parser. A new credential or new terms are
`L5`.

### 3.4 What breaks a feed

| Cause | How it shows | Response |
|---|---|---|
| The publisher changes a field or a format | Validation failures | Reviewed fix, `L4` |
| The publisher changes meaning and keeps the shape (a unit, a time zone, a revised basis) | Often nothing; sometimes the sanity check | The dangerous one. Corroborate the fields a deal model reads |
| The address or interface version moves | Not found, or a redirect | `L4`; a redirect is not followed blindly |
| The publisher lowers a limit or refuses the client | Rate-limit answers, refusals | Slow down. Never route around; a request to the publisher is a draft the owner sends |
| The terms change | The re-read date on the licence record, or a notice | Pause until a person re-reads |
| A credential expires | Authentication failure | Pause; rotation under [20](20-Secrets-Management.md) |
| An outage at the publisher | Timeouts | Retry, then refetch, `L3` |
| A mail template changes, or alerts stop | Parse failures; silence past the expected cadence | Parser change at `L4`. Silence is an alert, not "no listings" |
| History is revised in place | A hash mismatch on refetch, or nothing | A correction row ([23](23-Data-Architecture.md)) |
| The platform's own change | The harness fails | Roll back, `L3` |

### 3.5 Inbound mail is the listing channel

```mermaid
flowchart TB
    M["Marketplace or broker alert"] --> BOX["Alias on a mailbox the owner controls"]
    BOX --> RAW["Raw message held once, by content hash"]
    RAW --> G["svc.sec.guard: sender checks, hostile-text screen"]
    G -->|"fails"| QN["Quarantine with reason"]
    G --> P["Parser: typed fields from the message body only"]
    P --> L["Listing candidate: source, received time, message hash"]
    L --> S["svc.acq.sourcing"]
```

- The owner subscribes under the owner's own account. `svc.id.mail` gives
  read-only access to the alias and nothing else in the mailbox.
- A message is delivered once and cannot be fetched again, so it is held as a
  raw object ([23](23-Data-Architecture.md)).
- **The parser follows no link, loads no remote image and opens no
  attachment** except a typed document handed to `svc.data.documents`.
  Following a link would be collecting from the site (`R-21`, `R-22`).
- Until a marketplace's terms on software reading its alerts are recorded
  (`R-46`, `OD-15`), its mail is handled as owner-supplied: the owner forwards
  what they choose.
- The platform never replies, never presses a contact button and never
  unsubscribes. Contacting a person is `L5`.

The document lane stays pure: bytes in, records and page citations out. The
caller reads the object, makes any model call through `svc.ai.gateway` and
writes the result, so `qip-ingest-fabric` keeps its stated property of
performing no I/O.

### 3.6 By Version

| Version | Feeds |
|---|---|
| A | The seven that exist; official interfaces and public files; alert mail; owner-supplied documents. Polling only; no inbound listener. A browser trial only if a subject is found (`Q-130`) |
| B | A read-only link to an owned company's accounts (`ASSESS`); webhooks once a listener exists behind the identity check |
| C | Streaming and licensed feeds; a connector platform is reassessed only if live feeds outgrow what the kit and one reviewer can hold |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.data.feed-health-changed.v1` | `svc.data.ingest` | feed id, from state, to state, failing check, evidence | `svc.data.catalog`, `svc.obs.slo`, `svc.eng.healing` |
| `evt.data.feed-repair-applied.v1` | `svc.data.ingest` | feed id, repair class, repairer, validator, harness report hash, way back | `svc.obs.audit`, `svc.data.voi` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/data/feeds` | Feeds with state, last run, health and licence state | L1 | state filter |
| `POST /v1/data/feeds/{id}/pause` | Pause a feed | L3 | reason |
| `POST /v1/data/feeds/{id}/repairs` | Apply a repair | L3 inside the class; otherwise it drafts an `L4` request | repair class, evidence |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `data.feed` | id, source_id, manifest_hash, connector_version, state, freshness_bound, credential_ref | `svc.data.ingest` | internal |
| `data.feed_run` | feed_id, started_at, outcome, records, quarantined, duplicates, checkpoint | `svc.data.ingest` | internal |

## 5. Brief coverage

| Directive | Decision |
|---|---|
| "Design an autonomous connector development capability." | An agent proposes; the harness and a reviewer decide; activation is `L4`. Autonomy covers writing and testing, not deploying |
| "Test connectors in isolation before production deployment." | The `Isolated` and `Shadow` states. The sandbox stage the finder lacks today is added before any new source goes live |

| Support | Verdict | Version | Exists today |
|---|---|---|---|
| REST APIs | ADOPT | A | The kit and seven connectors |
| GraphQL | HOLD: no Version A source needs it | C | None [V] |
| WebSockets | HOLD for new domains | C | A manifest value and a depth adapter; no client in the transport library [V] |
| Webhooks | DEFER until a listener exists | B | None [V] |
| RSS | ADOPT where the terms allow | A | Descriptor only |
| CSV | ADOPT | A | Descriptor only |
| JSON | ADOPT | A | Every existing connector |
| XML | ADOPT, for filings and registries that publish it | A | Descriptor only |
| Parquet | ADOPT as the platform's own layer format, and as input where offered | A | Descriptor only |
| PDF | TRIAL: extraction with reconciliation, each value cited to a page | A | None [V] |
| HTML | TRIAL: given pages, the operator's tool, proposals only | A | The governed scraper in `scripts/scraper/` |
| Authorized browser extraction | TRIAL only where terms allow; no subject yet (`Q-130`) | A B | Installed for interface tests |
| Streaming protocols | HOLD | C | Envelope and transports for the paper cycle |
| Email reports | ADOPT | A | None [V] |
| Authorized file transfers | ADOPT for files placed in a store the owner controls; no file-transfer client | A | None [V] |

| Generate proposed | What the proposal contains | Checked by |
|---|---|---|
| Connector implementations | Code against the kit's trait, inside an existing ingestion crate | A reviewer and the harness |
| Data schemas | The record type and its version; the dataset row of [23](23-Data-Architecture.md) | Schema tests |
| Transformation logic | Mapping to standard units, identifiers and the four times; no silent default | Fixtures with expected output |
| Scheduling policies | Poll interval and freshness bound, inside the publisher's stated limit | A test against the licence record's limit |
| Authentication configurations | A reference name only. The value never appears in a proposal, a prompt or a log | The secret scan |
| Validation rules | Required fields, types, ranges, the duplicate key | Removing a rule must fail a fixture |
| Error handling | Timeout, backoff and a quarantine reason for each emulator failure | The emulator's failure fixtures |
| Monitoring | Heartbeat, health observations, a freshness objective | [91](91-Observability-SRE.md) |
| Integration tests | A contract harness run on recorded fixtures, failures included | The contract report attached to the change |
| Documentation | The source's row, its licence record, what breaks it, how to pause it. The missing guide is written first | The documentation gate |

| Detect and repair | Detected by | Repair | Level |
|---|---|---|---|
| Incompatible schemas | Validation; drift class | Quarantine, pause, a reviewed mapping change | L4; an additive field is L3 |
| Missing values | Completeness below the threshold | Never filled in. The record is marked incomplete or quarantined | L3 |
| Broken integrations | Harness or heartbeat | Roll back to the last released version | L3; the fix is L4 |
| Duplicate information | Fingerprint window; content hash | Drop it. The same key with different bytes is a correction | L3 |
| Provider outages | Timeouts; a silent heartbeat | Backoff, then refetch from the checkpoint | L3 |
| Expired credentials | Authentication failure | Pause; rotate through `svc.id.secrets` | L3 if the rotation is pre-approved, else L5 |
| Stale data | Freshness bound passed | Mark stale; decisions stop using it past its stated age | L3 |
| Incorrect values | Range checks; an independent source | Quarantine. A correction is a new row, never an overwrite | L3; a rule change is L4 |

The verdicts below are the rows of [100](100-Technology-Selection.md),
unchanged. The brief's "Custom connectors" is that document's "Custom feed
development".

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Scrapy | HOLD | — | A crawling framework for a platform whose legal posture forbids most crawling (`R-21`, `R-22`) | The governed scraper in `scripts/scraper/` for permitted pages |
| Playwright | TRIAL | A B | Already installed for interface tests. Renders a page only where the terms allow and no interface exists; never to defeat a check | — |
| Crawlee | HOLD | — | Overlaps the two rows above | — |
| Airbyte | HOLD | — | A platform of many containers for a handful of sources [A] | Typed connectors |
| dlt | ASSESS | B | A small library for pulling an owned company's systems into files and tables; sandbox only | Typed connectors |
| Apache NiFi | HOLD | — | A flow platform on the JVM; far beyond the workload | — |
| Custom connectors | ADOPT | A B C | Small typed connectors in `qip-ingest-fabric`, `qip-market-ingestion` and `qip-data-finder`, each behind a committed licence record (ADR 0157) | — |

## 6. Controls and authorization

| Action | Level |
|---|---|
| Read feed state, runs and health | L1 |
| Write a connector proposal; run it against the emulator | L2 |
| A repair inside the class; pause; quarantine | L3 |
| First activation; a change to address, mapping, unit, sign-in or rate | L4 |
| A new credential, new terms, any message to a publisher | L5 |

- **Protected**: credentials. A feed holds a reference name; `svc.id.secrets`
  uses the value on its behalf. Secrets never enter a prompt, a log or a
  proposal.
- **Untrusted by type**: a body cannot invoke a tool, change a policy or
  spend a budget (`qip-web-trust`, the data-only path). Listing text is data.
- **Classification**: public data is public; alert mail is internal; an
  attachment received under an agreement is confidential from intake
  ([24](24-Data-Governance.md)).
- **Financial control**: a feed cannot incur a fee by itself. A metered
  interface carries its ceiling in the manifest and stops at it.
- **On failure** a feed pauses and its items go stale. There is no silent
  switch to another source.

## 7. Cost and value

- **Unit**: one feed-month. Building is paid once; upkeep is paid for as long
  as the feed lives.
- **Drivers**: live feeds times their breakage rate, which is [U] until
  measured; model tokens per extracted page, [U]; the owner's minutes per
  `L4` review.
- **Value hypothesis**: the mail lane is the cheapest lawful route to deal
  flow. It has no fee and needs no extraction from a site.
- **Stop condition**: a feed whose source is retired under
  [22](22-Value-of-Information.md) is stopped and its connector removed in
  the next release. The eight placeholder connectors are left as they are and
  not extended.

## 8. Validation

Proposed tests:

- `a_connector_cannot_be_activated_without_a_clean_contract_report`.
- `a_repair_outside_the_approved_class_is_refused_at_l3`: a mutation that
  adds "change the address" to the class must fail it.
- `the_mail_parser_follows_no_link_and_loads_no_remote_content`: the fixture
  first asserts that the message contains a link.
- `a_message_delivered_twice_is_stored_once`.
- `silence_past_the_expected_cadence_raises_an_alert`.
- `a_credential_value_never_appears_in_a_proposal_a_prompt_or_a_log`.

Measures: time from a break to its detection, at most two poll intervals [A];
feeds live without a contract report, none; repairs at `L3` against `L4`,
reported monthly.

## 9. Risks and open questions

The scenarios are in [97](97-Failure-Scenarios.md).

| Risk | Effect | Response |
|---|---|---|
| A publisher changes meaning without changing shape | Wrong numbers reach a valuation | Corroboration for the fields a deal model reads; quarantine, not correction |
| The alert alias is an open door: anyone can send to it | Hostile text reaches an agent | The guard; sender checks; typed fields only; text is never an instruction |
| Marketplaces stop sending, or forbid software reading | Deal flow narrows | The owner-supplied lane; `OD-15` |
| A generated connector passes tests its author wrote | A broken feed goes live | Fixtures recorded by another principal; tests the author cannot edit ([86](86-Autonomy-Authorization.md)) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-128 | May the transport carry a declared user agent per source, with contact details the owner chooses? Today it sends one fixed value, which is why the filing system could not be admitted | Owner, by ADR; it changes every connector | Any publisher whose access rule asks for a declared client |
| Q-129 | Are the five repairs of section 3.3 the approved class, and which principal validates each? | Owner | Any repair at `L3` |
| Q-130 | Is there a Version A or B source whose terms permit rendering and that offers no interface? None was identified, so the browser trial has no subject | Owner and the first procurement cases | Any use of browser extraction |
