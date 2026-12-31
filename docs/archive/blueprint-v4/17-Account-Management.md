# 17. Account management

> [Blueprint v4](README.md). Built today: venue and source registrations only. Authority: proposes; owner signs up.

## What the brief asks for, and the limit

An engine that opens accounts by itself is mostly forbidden by providers and unsafe. The useful part is **knowing**: which accounts exist, what they cost, what they can do, when they expire, and how to get out. So the registry comes first, and sign-up stays with the owner except where a provider offers an official interface for it, such as cloud service identities.

## Lifecycle

```mermaid
stateDiagram-v2
  [*] --> DISCOVER
  DISCOVER --> EVALUATE
  EVALUATE --> AUTHORIZE: owner approves
  AUTHORIZE --> REGISTER: owner, or official interface
  REGISTER --> VERIFY: owner completes checks
  VERIFY --> PROVISION: secret into the store
  PROVISION --> CONNECT
  CONNECT --> MONITOR
  MONITOR --> RENEW
  RENEW --> MONITOR
  MONITOR --> ROTATE
  ROTATE --> MONITOR
  MONITOR --> SUSPEND: unusual use
  SUSPEND --> MONITOR: owner clears it
  SUSPEND --> REVOKE
  REVOKE --> RETIRE
  RETIRE --> [*]
```

| Stage | Who | Automatic part |
|---|---|---|
| Discover, evaluate | Platform | Need, price, terms summary |
| Authorize, register, verify | Owner | Form prepared, facts never invented |
| Provision, connect | Platform | Secret reference, narrow scope, test call |
| Monitor, renew, rotate | Platform | Renewal monitoring, expiry, quota, last use, reminders |
| Suspend | Platform, at once | Allowed alone, because it only reduces reach |
| Revoke, retire | Owner; platform for its own service identities | Checklist, cancelled subscription confirmed |

## Kinds of account

| Kind | First version | Automatic sign-up? |
|---|---|---|
| Email accounts, email aliases | One domain, aliases by purpose ([18](18-Email-Management.md)) | Aliases yes |
| Service accounts, cloud identities | Workload identity | Yes, by reviewed Terraform |
| Data provider accounts, API accounts, developer accounts, research subscriptions, commercial software accounts | Owner | No |
| AI provider accounts | Owner, with a hard spend limit at the provider | No |
| Brokerage integrations, financial exchange integrations | Sandbox only | No. Financial onboarding is the owner's |
| Business marketplace accounts | Owner, alerts to an alias | No |
| Authorized lender portals, authorized investor portals | Owner only; platform holds no login | Never |
| Virtual data rooms | Owner downloads, uploads files | Never |
| Portfolio company integrations | Read-only, one per company | No |

## Registry record

| Field | Note |
|---|---|
| Account owner, provider, purpose | A legal person or entity, never an agent |
| Associated applications, associated agents | Who may use it |
| Authorized permissions | Scopes as granted, checked monthly against scopes used |
| Secret vault references | A name. **Never the value** |
| Subscription expenses, usage quotas, renewal dates | Feed the cost page |
| Recovery procedures | Where the recovery code is kept: offline, owner |
| Last activity, retirement criteria | Drives cancellation |

## Limits that do not move

Never fabricate identities, bypass verification or evade service restrictions. One real identity per provider. Financial onboarding, identity verification, contractual commitments and material changes to financial permissions need the owner each time. The brief lists many account types; the count is a cost, not an achievement. Target for Version A: under 25.

## Failure

Provider locks the account: the registry shows what stops, the alternative and the appeal contact. Owner loses the phone: recovery codes on paper in two places, tested once a year.
