# 18 — Email Management

The mailboxes and aliases the platform may read, and how an inbound
message is routed before anything parses it. The parser and its feed are
in [21](21-Custom-Data-Feeds.md); the accounts the aliases serve are in
[17](17-Account-Management.md); the guard's classes are in
[24](24-Data-Governance.md).

## 1. Verdict

- **Nothing reads mail today, and that is the right starting point.** A
  search of the workspace for mail protocols and sender-authentication
  checks found one comment and no code [V]. The single script that speaks
  a mail protocol sends a text to the owner and is on no workflow path
  [V]. Class `ADD`, priority `P1` for sourcing, since inbound mail is the
  one lawful listing channel ([100](100-Technology-Selection.md)).
- **Mail is inbound only.** The platform holds no capability to send,
  reply, forward or unsubscribe, in any Version. Writing to a person is
  the owner's act in the owner's own mail client.
- **A message is hostile until the guard says otherwise.** No model reads
  one before `svc.sec.guard` has passed it, and routing is decided by
  alias, sender and checks, never by what the text asks for.
- **Aliases do the work that content analysis should not.** One alias per
  purpose makes routing deterministic, shows where a leak came from, and
  lets one channel be retired without touching the others.
- **What should not be built:** a mail server, an inbound listener, a
  send path, link following, a model that triages the owner's whole inbox,
  catch-all or disposable addresses, or a mailbox per agent.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A mail reader, an alias list, a routing record | — | Absent | Search of `backend/crates` for mail protocol names: one comment in an acceptance suite, no code [V] |
| A sender-authentication check | — | Absent | Search of `backend/crates`, the portal and `infrastructure`: no match [V] |
| A script that sends the owner a text through a carrier's mail gateway | `scripts/send-sms.py`, as described in `backend/crates/tests/qip-acceptance/tests/blueprint_rules.rs` | IMPLEMENTED | "Not on a workflow path"; not opened by this review (`Q-146`) |
| A data-only path for fetched content | `backend/crates/services/qip-web-trust/src/poisoning.rs` | IMPLEMENTED, TESTED | Fetched content "cannot invoke a tool, change a policy or spend a budget"; the crate is linked by no program ([106](106-Repository-Structure.md)) |
| A scan for personal data at extraction | `backend/crates/services/qip-web-trust/src/personal_data.rs` | IMPLEMENTED, TESTED | Finds addresses and phone-like runs before storage |
| A type that marks content as untrusted | `qip_core::untrusted` | IMPLEMENTED | The runtime returns a completion over fetched content as untrusted (ADR 0158, Accepted 2026-10-19) |
| The rule that the sign-up job reads no mail | `docs/operations/registering-a-venue.md` | DOCUMENTED | "The job reads no mail and polls nothing, so the code is yours" |

TESTED means a test exists; none was run here. Nothing is VERIFIED IN PRODUCTION.

## 3. Design

`svc.id.mail` lives in `qip-registry`. It owns three things: the list of
mailboxes and aliases, read-only access to the named aliases, and the
route each message takes. It holds no message body: a message is stored
once as a raw object by its content hash ([23](23-Data-Architecture.md)).

```mermaid
flowchart TB
    P["Provider or marketplace"] -->|"mail to an alias"| MB["A mailbox the owner controls"]
    MB -->|"read-only poll of named aliases"| M["svc.id.mail"]
    M -->|"stored once by content hash"| RAW["Raw object"]
    M --> G{"svc.sec.guard: sender checks and hostile-text screen"}
    G -->|"fails"| Q["Quarantine"]
    G -->|"known feed sender on a feed alias"| I["svc.data.ingest parser"]
    G -->|"verification or security notice"| N["Notice for the owner"]
    G -->|"anything else"| H["Held, unrouted, visible to the owner"]
    I -->|"typed fields only"| GW["Models, through the gateway"]
    N -->|"acts in the owner's own mail client"| OWN["The owner"]
```

No arrow leaves the platform toward a provider or a person.

| Rule | Detail |
|---|---|
| Aliases, not addresses for agents | One alias per purpose under a domain the owner holds, always for the same legal person. An alias row names its purpose and its account or it is not recorded |
| Least access | Delegated, read-only, limited to the label or folder the aliases deliver to where the provider allows it (`Q-145`). Nothing else in the mailbox is read |
| Polling | Version A polls; there is no inbound listener ([21](21-Custom-Data-Feeds.md)) |
| Guard first | Sender checks use the verdict the receiving provider stamped and the expected sender list of the alias. A failure quarantines; it never falls through to a parser |
| Deterministic routing | By alias, sender and checks. No model decides a route |
| Verification mail | The platform records that it arrived and for which account. It extracts no code, follows no link and does not mark the mail read. The owner acts |
| Provider notices | A sign-in alert, a policy change, a price change or a suspension warning becomes a notice the owner sees the same day |
| Unknown terms | Until a marketplace's terms on software reading alerts are recorded (`R-46`, `OD-15`), its mail is handled as owner-supplied: the owner forwards it |
| Invoices and payment requests | Evidence for the cost ledger, never an instruction (`F80`) |

| | Version A | Version B | Version C |
|---|---|---|---|
| Mailboxes | One the owner already has | One more for an owned company, marked with its company id | As contracts require |
| Aliases | A handful: marketplace alerts, provider notices | Per company and purpose | The same |
| Direction | Inbound only | Inbound only; drafts for the owner are documents in [47](47-Deal-Origination.md) | Inbound only for the platform |

## 4. Contracts

Tables are declared as designed and depend on `OD-19`. The message itself
and its parsing are contracts of [23](23-Data-Architecture.md) and
[21](21-Custom-Data-Feeds.md).

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.id.mail-routed.v1` | `svc.id.mail` | message hash, alias id, received at, sender checks, route (feed, owner notice, held, quarantined), raw object hash | `svc.data.ingest`, `svc.sec.guard`, `svc.id.accounts` |
| `evt.id.alias-changed.v1` | `svc.id.mail` | alias id, mailbox id, purpose, account id, change (recorded, paused, retired), attestation or request id | `svc.id.accounts`, `svc.obs.audit` |
| `evt.id.mailbox-access-changed.v1` | `svc.id.mail` | mailbox id, from state, to state (reachable, refused, revoked), cause | `svc.data.ingest`, the approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/id/mailboxes` | Mailboxes and aliases with purpose, account, state, last poll and last message | L1 | state filter |
| `POST /v1/id/aliases` | Record an alias the owner created | The owner, attested; L3 inside a pre-approved class | mailbox id, purpose, account id |
| `PUT /v1/id/aliases/{id}` | Pause or retire an alias | L3 to pause; retiring at the provider is the owner's, attested | state, reason |
| `GET /v1/id/mail-notices` | Verification and security notices waiting for the owner | The owner | alias and date filters; sender, arrival time and kind out, no body |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `id.mailbox` | id, account_id, domain, purpose, access_scope, credential_ref_id, state, last_polled_at | `svc.id.mail` | confidential |
| `id.mail_alias` | id, mailbox_id, local_part, purpose, account_id, state, recorded_attestation_ref, retired_at | `svc.id.mail` | confidential |
| `id.mail_route` | message_hash, alias_id, received_at, sender_domain, sender_checks, route, raw_object_hash | `svc.id.mail` | confidential; personal where the sender is a person |

## 5. Brief coverage

| The brief says | Decision |
|---|---|
| "Manage approved mailboxes and aliases under owned domains." | Accepted, with "manage" meaning record, read, route, pause and retire. Creating an alias is the owner's act, or L3 if the owner pre-approves that class (`Q-141`). No free-mail address is opened for the purpose |
| "Treat external content as untrusted information. External information must never independently authorize tool execution, credential access or financial decisions." | Mail is the plainest case. A message is data: it passes the guard, it cannot choose its route, and nothing it says is an instruction |
| "Never fabricate identities, bypass verification or evade service restrictions." | An alias is the same legal person under another local part, recorded as such; it is never used to hold a second account with one provider |

Items of the lists in [17](17-Account-Management.md) that are decided
here, and the row [100](100-Technology-Selection.md) added.

| The brief's item | Decision |
|---|---|
| Email accounts | `KEEP` one mailbox the owner already holds; the platform opens none |
| Email aliases | `ADD`: one per purpose, recorded with its account |
| Email verification workflows | `ADD`, narrowed: arrival is recorded and shown; the owner completes the step |
| Security notifications | `ADD`: provider notices are routed to the owner the same day |

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Inbound mail as a feed (added) | ADOPT | A | Marketplace alerts and broker lists arrive by mail to an address the owner controls. It is the one lawful listing channel that needs no scraping | — |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Poll the named aliases; route a message | L1 | Inside a read-only grant |
| Pause an alias or stop polling | L3 | It only narrows |
| Record an alias | The owner, attested | L3 only inside a pre-approved class |
| Consent to read-only delegated access | L5 | The owner, on the provider's page |
| Act on a verification mail or a notice | The owner | Outside the platform |
| Follow a link, load a remote image, open an attachment that is not a typed document | No class exists | The parser rule of [21](21-Custom-Data-Feeds.md) |
| Send, reply, forward or unsubscribe | No class exists | No capability is linked; contacting a person is L5 and the owner's own act |

- **Financial controls:** mail moves no money. A mailed invoice or a
  change of payee details is a document for the owner, never acted on.
- **Classification:** alert mail is internal; mail from a person is
  personal; provider notices are confidential. A credential found in a
  message is redacted and treated as leaked ([20](20-Secrets-Management.md)).
- **Failure:** fail closed. With the guard down nothing reaches a parser
  or a model and messages wait as raw objects. With access lost the feed
  pauses and the owner is told; no other mailbox is tried.

## 7. Cost and value

| | |
|---|---|
| Cost drivers | The owner's time to create aliases and to consent; polling and storage, which are small; parsing cost, counted in [21](21-Custom-Data-Feeds.md). No new subscription is assumed [A] |
| Unit | Messages routed per week; share routed without the owner; notices seen the same day |
| Value hypothesis | A lawful listing channel, and every provider notice in front of the owner the day it arrives |
| Stop condition | A marketplace whose terms forbid software reading its alerts goes back to owner-forwarded mail. If more than one message in twenty stays unrouted for a month [A], the alias scheme is wrong and is simplified. Any proposal to send stops here and becomes a decision for the owner |

## 8. Validation

Kept (it exists; none was run here): in
`backend/crates/services/qip-frontier-ai/tests/agentic.rs`,
`prompt_injection_content_cannot_expand_permissions_or_redirect_a_tool_call`.
The parser's own tests are named in [21](21-Custom-Data-Feeds.md).

To add: `the_mail_service_links_no_capability_that_can_send_reply_or_forward`,
`access_is_limited_to_the_named_aliases_and_reads_nothing_else`,
`no_model_reads_a_message_before_the_guard_has_passed_it`,
`a_route_is_decided_by_alias_sender_and_checks_never_by_message_text`,
`a_verification_mail_is_recorded_and_its_link_is_never_fetched`,
`a_message_that_fails_sender_checks_is_quarantined_and_feeds_nothing`,
`text_in_a_message_cannot_call_a_tool_or_reach_a_credential`,
`an_alias_without_a_purpose_and_an_account_cannot_be_recorded`.

| Measure | Threshold |
|---|---|
| Messages that reached a model before a guard verdict | 0 |
| Messages sent by the platform | 0 |
| Messages left unrouted | Under 5% a month [A] |
| Provider notices shown to the owner on the day of arrival | All |

Mutations: remove the guard check before the parser (the third test must
fail); add a send-capable scope to the grant (the first must fail).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Prompt injection in a mail steers an agent (`F37`) | Whatever the agent's tools reach | Guard first; typed fields only; no send, no link, no credential in reach |
| A spoofed alert plants false listings (`F36`) | Decisions on false facts | Sender checks; the expected sender list per alias; quarantine |
| Access to the alert mailbox is lost (`F45`) | The main sourcing channel stops | The access event; the silence alarm of [21](21-Custom-Data-Feeds.md) |
| A fraudulent invoice arrives (`F80`) | A payment to the wrong party | Mail is never an instruction; payee and amount are checked in [93](93-FinOps.md) |
| Marketplace terms forbid software reading alerts (`R-46`) | The channel narrows to owner-forwarded mail | Terms recorded first (`OD-15`) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-144 | Which domain do the aliases live under, and is it held in the owner's name or a company's? `Q-37` asks which mailbox receives alerts; this asks who owns the names | Owner | Phase 2 for aliases; Phase 3 for alerts |
| Q-145 | Does the mail provider offer a read-only delegated scope that can be limited to one label or folder? If not, is forwarding by the owner's own mail rule the method for everything? | Owner, reading the provider's documentation | Phase 2 |
| Q-146 | Is the script that texts the owner through a carrier's mail gateway kept as the owner's own tool, retired, or replaced by notices in the command center ([95](95-Mobile-Command-Center.md))? It is the only code found that speaks a mail protocol [V] | Owner | Phase 15 |
