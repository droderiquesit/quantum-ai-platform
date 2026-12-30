# 87. Cloud infrastructure

> [Blueprint v4](README.md). Built today: 32,198 lines of Terraform for Google Cloud, four environments, never applied. Authority: nothing provisioned by this review.

## Version A: one server

```mermaid
flowchart TB
  PH[Phone] -->|TLS, passkey| PX[Access proxy]
  subgraph HOST[One 8 GB Linux host]
    PX --> WEB[Portal]
    WEB --> API[API]
    API --> DD[Deal desk]
    GW[Model gateway]
    FE[Fetcher and mail reader]
    PAPER[Paper runtime]
    EG[Outbound proxy:<br/>allowed hosts only]
    DD --> GW --> EG
    FE --> EG
  end
  EG --> NET((Named hosts))
  HOST -->|hourly, encrypted| B2[Storage at a second provider]
  UP[Outside uptime check] --> PX
```

About $10 a month for the host (S19), $1 to $2 for backup, and $1 for the domain. The images are the same containers as today, so the cloud path stays open.

**Why not serverless?** Cloud Run's free allowance (S19) could carry the portal and API. The event log wants one writer and a disk that stays, and the existing cloud design brings a database, a load balancer and a key service that together cost hundreds a month. One host is dull, visible and cheap. If the owner prefers no server to patch, portal and API on Cloud Run with files in object storage is the alternative to test in phase 1.

## Options

| Option | Verdict |
|---|---|
| Google Cloud | Keep the code for Version B and C |
| Azure, AWS | Reject for now; no reason to learn a second cloud |
| Dedicated servers, rented virtual server | Adopt for A |
| Local AI infrastructure | Hold; only for confidential files |
| Hybrid cloud | Backup elsewhere is the useful part of the idea |
| GPU providers | By the hour, for a study, with a cap |
| Kubernetes, Crossplane | Hold |
| Serverless computing | Alternative above |
| Docker, Terraform | Keep |
| Argo CD | Hold |
| Prometheus, Grafana | Assess in B |
| OpenTelemetry | Assess in B |
| Datadog | Reject on price for one host |

## Planes

The brief asks for sixteen separate planes. **Separation is right, and sixteen networks are not.** In Version A they are separated by process user, folder rights and allowed hosts:

| Boundary | Planes inside |
|---|---|
| Authority | Control plane, identity plane, security plane, independent risk plane |
| Money records | Accounting plane, financial execution plane (paper) |
| Work | Data plane, inference plane, acquisition research plane, portfolio operations plane, observability plane |
| Laboratory | Research plane, simulation plane, AI training plane, quantum research plane, engineering plane |

No path leads from Laboratory to Authority or Money records. In B these become separate hosts, in C separate accounts.

## When to grow

Host above 70% for a month; a customer contract with an availability promise; a second person who needs access; or data that must stay in another country. Avoid premature infrastructure complexity.
