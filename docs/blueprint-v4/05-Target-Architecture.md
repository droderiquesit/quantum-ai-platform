# 5. Target architecture and three versions

> [Blueprint v4](README.md). Built today: parts marked in the table. Authority: per version.

## Version A, bootstrap: what to build now

One small server, files and an event log, one web app and one model gateway. No database server. Cost $55 to $250 a month ([93](93-FinOps.md)).

```mermaid
flowchart LR
  MAIL[Owner's mailbox<br/>listing alerts, files] --> IN[Intake]
  PUB[Public data<br/>EDGAR, SBA, statistics] --> IN
  IN --> CL[(Claims, files,<br/>event log)]
  CL --> DD[qip-dealdesk<br/>arithmetic]
  GW[Model gateway<br/>budget cap] --> CL
  DD --> API[qip-api] --> WEB[Portal on the phone]
  CL --> BK[Encrypted copy<br/>at a second provider]
```

| Priority in the brief | How Version A meets it |
|---|---|
| Open-source technology | Rust, Next.js, SQLite or files, restic-style encrypted backups |
| Economical infrastructure | One 8 GB host near $10 a month (S19), no managed database |
| AI model routing | Three price tiers and a daily cap |
| Data acquisition | Email alerts, EDGAR, SBA loan files, official statistics |
| Research | One trial registry, one question at a time |
| Business discovery, acquisition screening | The reason this version exists |
| Financial modeling, simulation | `deal_model.py` rules moved into Rust |
| Paper trading | Existing runtime, one instance, real daily prices |
| Mobile management | Inbox, deals, money, stop |
| Essential risk controls | Deal rejection rules, spend cap, stop switch |

## Version B, growth: only after paying customers or a purchase

Adds a managed PostgreSQL projection, a second host, a queue, and one person part-time.

| Introduced | Trigger |
|---|---|
| Additional data sources | One source has improved ten decisions |
| Scalable processing | One host above 70% for a month |
| Advanced AI | A measured task where the small model fails |
| Financing intelligence | First letter of intent |
| Portfolio company integrations | First company owned |
| Autonomous engineering | 20 repaired defects with no reversal |
| Advanced simulation | A decision that three scenarios cannot settle |
| Additional revenue capabilities | First line profitable for three months |

## Version C, enterprise: a sketch on purpose

| Designed for | Trigger | Reuse |
|---|---|---|
| Global infrastructure, multi-region resilience, distributed intelligence | A paying commitment that names an availability level | Existing Terraform and edge cells |
| Specialized AI infrastructure, advanced research computing | Yearly model bill above the cost of owned hardware for six months | None now |
| Private equity operations, multiple portfolio companies | Third company | Entity-keyed books |
| Advanced financial controls, comprehensive governance | Outside investors, audit duty | Risk engine |
| Commercial product management | Two products with paid staff | None now |

## Migration paths

| Path | Steps | What must not change | Way back |
|---|---|---|---|
| A to B | Replay the event log into PostgreSQL; run both for 30 days; compare daily; switch reads | Log format, claim ids, entity ids | Point reads at files again |
| B to C | Split by engine, not by layer; one region at a time; first the one a customer pays for | Same | Region off, traffic to the first |
| B to A | Export, stop paid services, one host | Same | This is the survival path, tested yearly |

The third row matters more than the second. **A platform that can shrink survives.**

## What the target leaves out

No Kubernetes, no service mesh, no stream platform, no graph database, no GPU, no quantum vendor, no multi-region setup. Each has a trigger in [document 100](100-Technology-Selection.md).
