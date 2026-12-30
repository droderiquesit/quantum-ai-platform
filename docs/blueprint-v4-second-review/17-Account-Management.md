# 17 — Account Management

The registry of every account the owner or a company holds with an outside
provider, and the thirteen states an account passes through. Principals are
in [19](19-Identity-Architecture.md), credentials in [20](20-Secrets-Management.md),
mail in [18](18-Email-Management.md), and cost in [93](93-FinOps.md).

## 1. Verdict

- **A seed exists, and it encodes the right refusal.** For data sources a
  record names the operator, the terms read and the credential's name;
  admission refuses a source without one: "anonymous or automated
  registration is not a path this platform offers" [V]. Two states, five
  fields; no renewals, costs, quotas or reviews [V]. `IMPROVE`, `P1`.
- **The states that create a relationship are the owner's and stay so.**
  AUTHORIZE, REGISTER and VERIFY end in the owner's attestation at L5; the
  platform prepares, reminds and records. This is stricter than v14.0
  section 70.1, which lets the system open some accounts itself.
- **The registry is a map for an attacker**: classed confidential, holding
  names of credentials and never values.
- **Version A needs about a dozen accounts [A], not seventeen kinds.** Live
  brokerage and exchange integrations are refused; five kinds wait for B or C.
- **What should not be built:** a platform process that registers,
  disposable addresses, second accounts, automatic renewal or payment. The
  one admitted automation, ADR 0041's operator-run job, is not extended.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A design for accounts and a register | `docs/blueprint/source/algorik-master-blueprint-v14.0.md`, section 70 | DOCUMENTED | Real names only; one purpose and one credential per account; closed after 90 days without paying its way |
| Renewal dates, costs, quotas, reviews, retirement | — | Absent | Search for external-account, renewal and subscription types in `backend/crates`: no match [V] |
| A registration record and registry for sources | `backend/crates/services/qip-data-finder/src/registration.rs`; ADR 0041 (accepted 2026-09-05) | IMPLEMENTED, TESTED | Source, operator, terms read, credential name; four kinds of requirement; a record with no operator cannot be built [V] |
| A pending-to-registered move, journaled | `backend/crates/runtime/qip-kernel/tests/registrations.rs` | TESTED | `an_operator_approval_moves_a_pending_source_to_registered_and_the_log_replays_it` |
| A job that types a sign-up form on the operator's machine | `scripts/venue-signup/`; `docs/operations/registering-a-venue.md` | IMPLEMENTED | Two recipes. Needs a named approval under 24 hours old; hands back at a bot check, an identity field or a code; no product crate names it, three acceptance suites do [V] |
| Anything deployed for this purpose | — | Not VERIFIED IN PRODUCTION | TESTED means a test exists; none was run here |

## 3. Design

`svc.id.accounts` lives in `qip-registry` and runs each account as a case of
`svc.ctl.workflow`: a state machine whose every move is an event (section 5).

```mermaid
stateDiagram-v2
    [*] --> DISCOVER
    DISCOVER --> EVALUATE: a named need
    EVALUATE --> AUTHORIZE: terms recorded, cost and exit stated
    EVALUATE --> [*]: an existing account serves, or terms forbid
    AUTHORIZE --> REGISTER: the owner approves
    REGISTER --> VERIFY: the owner registers and attests
    VERIFY --> PROVISION: the owner passes the provider's check
    PROVISION --> CONNECT: a scoped credential is in the store
    CONNECT --> MONITOR: a first brokered read succeeds
    MONITOR --> RENEW: a renewal date nears
    RENEW --> MONITOR: the owner renews
    MONITOR --> ROTATE: schedule, expiry or incident
    ROTATE --> MONITOR: new works, old disabled
    MONITOR --> SUSPEND: unused, breached or stopped
    SUSPEND --> MONITOR: the owner reinstates
    RENEW --> REVOKE: not renewed
    SUSPEND --> REVOKE
    REVOKE --> RETIRE: access removed and attested
    RETIRE --> [*]
```

Four rules make the machine safe.

1. **One account per provider per legal person**, held as a constraint.
   A request for a second is refused, not routed to another address.
2. **No state is skipped.** CONNECT needs the owner's attestations for
   REGISTER and VERIFY and a licence record.
3. **Use goes through the broker** ([20](20-Secrets-Management.md));
   SUSPEND disables the reference, so stopping needs no provider.
4. **The registry is compared with the world each month**: the provider's
   account page and the card statement of [93](93-FinOps.md). A difference is an event.

Version A: accounts the owner already holds plus those a procurement case
approves ([16](16-Data-Procurement.md)). B: an owned company's accounts. C: none new.

## 4. Contracts

Tables are declared as designed and depend on `OD-19`. The renewal reminder
is `evt.acct.renewal-due.v1` of [93](93-FinOps.md), which reads the dates held here.

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.id.account-required.v1` | `svc.id.accounts` | need id, provider, purpose, the decision or service that needs it, an existing account that may serve | `svc.data.procure`, the approvals inbox |
| `evt.id.account-state-changed.v1` | `svc.id.accounts` | account id, from state, to state, actor, request id or attestation, reason | `svc.id.secrets`, `svc.acct.finops`, `svc.obs.audit` |
| `evt.id.account-drift-found.v1` | `svc.id.accounts` | account id, what differs between registry, provider and statement, evidence | The approvals inbox, `svc.acct.finops` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/id/accounts` | The registry with every field and state | L1 | state, kind and provider filters |
| `GET /v1/id/accounts/{id}` | One account with its history, links and reviews | L1 | — |
| `POST /v1/id/accounts` | Record a need, or an account the owner already holds | L2 for a need; the owner for an existing account | provider, purpose, kind, evidence links |
| `POST /v1/id/accounts/{id}/transitions` | Move one state | L3 where section 5 says so; otherwise it drafts the L5 request | target state, evidence links |
| `POST /v1/id/accounts/{id}/reviews` | Record an access review | L3 | findings, next review date |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `id.account` | id, kind, provider, purpose, owner_principal, state, permissions, renewal_date, expense_ref, quota, recovery_ref, last_activity_at, retirement_criteria | `svc.id.accounts` | confidential |
| `id.account_transition` | account_id, from_state, to_state, actor, request_id, attestation_ref, at, reason | `svc.id.accounts` | confidential |
| `id.account_link` | account_id, linked_kind, linked_id, permission | `svc.id.accounts` | confidential |
| `id.access_review` | account_id, reviewed_at, reviewer, findings, next_review_at | `svc.id.accounts` | confidential |

## 5. Brief coverage

| The brief says | Decision |
|---|---|
| "The platform should identify when new external accounts are required and manage their authorized lifecycle." | Accepted. A need is raised by a procurement case, a feed or a deal and names the decision it serves |
| "Support authorized automated provisioning through organization-controlled identities and provider-supported registration interfaces." | Narrowed. No platform process registers; that refusal is already in code [V]. Automated: provisioning inside an account the owner already holds (a scoped key, an alias, a cloud identity by a reviewed plan). Outside the platform, the operator may run the typing job of ADR 0041. More waits on a provider's terms admitting an automated agent (`Q-125`) |
| "Financial onboarding, identity verification, contractual commitments and material changes to financial permissions require appropriate owner authorization." | L5 each time; "Financial account creation" is protected in [86](86-Autonomy-Authorization.md) |
| "Never fabricate identities, bypass verification or evade service restrictions." | Already structural for sources: no record without a named operator [V]. Rules 1 and 2 extend it to every kind; a check meant to keep automation out is left to the owner |

The brief's "Support" list. `Who` is who registers.

| The brief's item | Version | Who | Decision |
|---|---|---|---|
| Email accounts | A | Owner | `KEEP` one mailbox the owner already has ([18](18-Email-Management.md)) |
| Email aliases | A | Owner, attested | `ADD` one alias per purpose |
| Service accounts | A | A reviewed plan, L4 | `KEEP`: one per purpose ([19](19-Identity-Architecture.md)) |
| Data provider accounts | A | Owner | `KEEP` the registration record that exists; extended with the registry's fields |
| API accounts | A | Owner | `ADD`: one key per purpose, in the store |
| Developer accounts | A | Owner | `KEEP`: those that exist are recorded, none created |
| AI provider accounts | A | Owner | `KEEP` one; a second waits on `Q-09` |
| Research subscriptions | B | Owner | `DEFER`: none without a named decision (`BP4-D12`) |
| Commercial software accounts | A | Owner | Recorded when held; none bought for the platform |
| Cloud identities | A | A reviewed plan, L4 | `KEEP`: federation only, no key file |
| Brokerage integrations | A | Owner | A provider's sandbox only, as the risk rules allow; opening it is "Financial account creation"; a live integration is refused by the paper-trading boundary (`OD-08`) |
| Financial exchange integrations | — | Nobody | No live integration; exchange data is a data provider account |
| Business marketplace accounts | A | Owner | `ADD`: the owner's own; alerts by mail; terms unread (`R-46`, `OD-15`) |
| Authorized lender portals | B | Owner | `DEFER`: used in person; only derived facts are stored (`OD-03`) |
| Authorized investor portals | C | Owner, with counsel | `DEFER` (`OD-14`) |
| Virtual data rooms | B | Owner, on a seller's invitation | No login is held; documents enter as owner-supplied and confidential ([24](24-Data-Governance.md)) |
| Portfolio company integrations | B | The company's own administrator | `DEFER` to [62](62-Portfolio-Company-Operations.md) |

The brief's "Account lifecycle". `L5*`: the owner acts outside and attests.

| State | Who acts | Level | What the platform does |
|---|---|---|---|
| DISCOVER | Any service | L1 | Raises the need; checks whether an existing account serves |
| EVALUATE | `svc.id.accounts` with `svc.data.procure` | L2 | Reads the terms into a licence record; states cost, value and exit |
| AUTHORIZE | The owner | L5 | Drafts the request and its challenge record |
| REGISTER | The owner | L5* | Prepares the approval record; no platform process fills a form (`Q-141`) |
| VERIFY | The owner | L5* | Shows the provider's verification mail; follows no link |
| PROVISION | The owner places the value | L5*; L3 inside a pre-approved class | Records the reference, scope, expiry and rotation class |
| CONNECT | The calling service | L3 | A first brokered read in shadow; writes the link rows |
| MONITOR | `svc.id.accounts` | L1 | Use against quota, last activity, cost, provider notices, the monthly comparison |
| RENEW | The owner pays | L5; L1 to remind | Reads the date; the reminder carries what the account changed |
| ROTATE | `svc.id.secrets` | L3 if pre-approved, else L5 | See [20](20-Secrets-Management.md) |
| SUSPEND | Any principal asks | L3 | Disables the reference; the account is untouched |
| REVOKE | The owner at the provider | L5* | Lists what to remove; a refused read proves it |
| RETIRE | `svc.id.accounts` | L3 after attestation | Closes the row, keeps the history, applies retention |

The brief's "Include" list.

| The brief's item | Decision | Where |
|---|---|---|
| Service-specific identities | `KEEP` | [19](19-Identity-Architecture.md) |
| Email verification workflows | `ADD`, narrowed: shown to the owner, who acts | [18](18-Email-Management.md) |
| Subscription management | `ADD`: the registry is the list; paying is L5 | Here; [93](93-FinOps.md) |
| Renewal monitoring | `ADD` | RENEW above |
| Account recovery | `ADD` as a record and a drill; recovery is the owner's act | `Q-142` |
| Access reviews | `ADD`, quarterly [A]; a late review suspends the account | The reviews path |
| Security notifications | `ADD`: a provider's notice reaches the owner the same day | [18](18-Email-Management.md) |
| Credential expiration | `ADD` | [20](20-Secrets-Management.md) |
| Subscription cancellation | L3 to propose; the owner cancels and attests | REVOKE above |

The brief's "account registry containing"; no field copies a fact held elsewhere.

| The brief's field | Held as | Note |
|---|---|---|
| Account owner | `owner_principal` | The owner or a company; never an agent |
| Provider | `provider` | With the licence record of its terms |
| Purpose | `purpose` | One per account |
| Associated applications | link rows | Feeds and services |
| Associated agents | link rows | Roles that may ask for a brokered use |
| Authorized permissions | `permissions` | Scopes at the provider, least rights |
| Secret vault references | rows in [20](20-Secrets-Management.md) | A name, never a value |
| Subscription expenses | `expense_ref` | A pointer into the cost ledger |
| Usage quotas | `quota` | The provider's limit and measured use |
| Renewal dates | `renewal_date` | Feeds the renewals calendar |
| Recovery procedures | `recovery_ref` | A pointer; recovery codes are secrets |
| Last activity | `last_activity_at` | From brokered uses |
| Retirement criteria | `retirement_criteria` | Written at EVALUATE (`Q-143`) |

## 6. Controls and authorization

- **Levels and protected acts:** per state, in the lifecycle table. Protected:
  "Financial account creation"; "New spending authority" for any paid plan.
- **Financial controls:** one budget category per account ([93](93-FinOps.md));
  the platform holds no payment method and never starts, renews or pays.
- **Classification:** confidential. No credential, recovery code, card
  detail or identity document is ever a row.
- **Failure:** fail closed. No licence record, a lapsed review or an
  unknown state means no use. A suspended account is not replaced.

## 7. Cost and value

| | |
|---|---|
| Cost drivers | The owner's time to register, verify and review each account; fees, held in [93](93-FinOps.md); one service in `qip-registry` |
| Unit | Accounts in MONITOR; owner-minutes per account per quarter; cost per account against the decisions it touched ([22](22-Value-of-Information.md)) |
| Value hypothesis | Every outside access is one the owner can list, price and end within a day |
| Stop condition | More than a dozen live accounts in Version A [A] means the mission widened without a decision. An account that cannot be tied to a decision by its review date is retired |

## 8. Validation

To add: `an_account_cannot_reach_connect_without_attested_registration_and_verification`,
`a_second_account_with_one_provider_for_one_legal_person_is_refused`,
`a_provider_without_a_licence_record_cannot_leave_evaluate`,
`a_suspended_account_refuses_every_brokered_use`,
`an_account_past_its_retirement_criteria_is_proposed_for_suspension`,
`the_registry_holds_no_credential_value_recovery_code_or_payment_detail`,
`a_brokerage_or_exchange_row_cannot_be_linked_to_any_caller`,
`every_state_has_exactly_one_level_and_one_actor`.

| Measure | Threshold |
|---|---|
| Unexplained differences at the monthly comparison | 0 |
| Accounts the owner's page does not show | 0, the done-test of v14.0 section 70 |
| Accounts in MONITOR with no brokered use in 90 days | Each proposed for suspension |

Mutations: drop the attestation check into VERIFY (test one fails); drop the uniqueness constraint (test two).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Account suspension by a provider (`F38`) | A feed, a model or mail stops | Terms read first; an exit recorded at EVALUATE; no second account |
| A renewal lapses or a payment fails (`F39`) | A source stops | The renewals calendar; the owner is reminded with the account's value |
| Each account costs owner time (`F85`) | Reviews are skipped | Few accounts; an unreviewed account is suspended, not trusted |
| The registry is read by the wrong party | A list of targets | Confidential class; no values; row access by principal ([105](105-Database-Design.md)) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-140 | Which accounts does the owner already hold that the platform would use, and in whose legal name is each: the owner's or a company's? The registry starts as this list | Owner | Phase 2 |
| Q-141 | ADR 0041 admits one automation: a job the operator runs on the operator's own machine that types a sign-up form under a named approval. Does it stand once "Financial account creation" is protected, and is anything pre-approved at L3, such as a scoped key or an alias inside an existing account? The proposal: the job stays and is not extended; those two are pre-approved | Owner (`OD-16`) | Phase 2 |
| Q-142 | Where does the owner keep recovery procedures and codes, and how often is recovery of each critical account drilled? The registry holds a pointer only | Owner | Phase 2 |
| Q-143 | Is v14.0's rule the retirement rule: closed after 90 days without paying its way? And who judges that when decisions are rare (`Q-133`)? | Owner | Phase 2 |
