# 102. Service catalog

> [Blueprint v4](README.md). Built today: existing services exist; new ones marked. Authority: per service.

## Services in Version A

| Service | State | Owns | Offers | Never does |
|---|---|---|---|---|
| `qip-api` | Exists | HTTP surface, sessions | [103](103-API-Contracts.md) | Business rules |
| Portal | Exists | Screens | Pages | Hold secrets, compute verdicts |
| `qip-dealdesk` | New | Listings, deals, verdicts, structures, initiatives | Functions called by the API | Network, model calls, contact with anyone |
| Intake | New | Raw mail and files, extraction jobs | Claims proposed | Follow links, send mail |
| Model gateway | Extends `qip-language-providers` and the agent runtime's gate | Keys, caps, call log | One call: task, input, budget | Tools for reading tasks |
| Claims store | New, on the event log | Claims, sources, entities | Query by entity, deal, time | Raise a label by itself |
| `qip-ledgerd` | Exists | Books | Post, balance, statement | Pay anyone |
| Account registry | New | Accounts, expiry, secret names | List, alert | Store secret values |
| Risk rules | Exists for trading; deal rules new | Limits | Pass or refuse with the reason | Loosen itself |
| Approval service | New | Proposals, approvals | Create, approve, refuse | Approve on silence |
| Scheduler | New, small | Job table | Run, suspend | Run beyond budget |
| Paper runtime | Exists | Strategies, simulator | Paper results | Real orders |

```mermaid
flowchart TB
  P[Portal] --> API[qip-api]
  API --> DD[qip-dealdesk]
  API --> AP[Approval service]
  API --> LG[qip-ledgerd]
  API --> AR[Account registry]
  IN[Intake] --> CS[(Claims store)]
  IN --> GW[Model gateway]
  DD --> CS
  DD --> RK[Risk rules]
  AP --> EV[(Event log)]
  DD --> EV
  LG --> EV
  SC[Scheduler] --> IN
  SC --> DD
  PR[Paper runtime] --> EV
```

New services are modules in at most three processes: web (API and desk), worker (intake, scheduler) and gateway. Twelve names do not mean twelve deployments.

## Boundaries

1. A service writes only its own store.
2. Intake may propose claims and nothing else.
3. The desk reads claims and never raw documents.
4. The gateway is the only holder of model keys.
5. Approval and risk have no dependency on what they judge.

## Failure of each

| Service down | Effect | Behaviour |
|---|---|---|
| Gateway | No reading or drafting | Arithmetic and records go on |
| Intake | No new listings | Mail waits at the provider |
| Desk | No verdicts | Last ones shown with date |
| Books | No postings | Proposals to pay blocked |
| Risk rules or approval | Nothing moves forward | By design |
| Event log | Everything stops writing | Read-only pages |

## Existing crates by future

| Future | Which |
|---|---|
| Used now | Core, events, storage, transport, ledger, API, licence gate, trial registry, paper runtime |
| Parked, compiled only when touched | Mesh, regional cells, quantum, strategy extras |
| Removal proposed | money-engine, daily-mandate, web-trust, frontier-ai, quantum-profit, release-assurance, ingest-fabric |
