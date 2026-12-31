# 100. Technology selection

> [Blueprint v4](README.md). Built today: see each row. Authority: new crates follow ADR 0109.

## Recommended stack

| Layer | Version A | Version B adds | Version C adds |
|---|---|---|---|
| Language | Rust; TypeScript for the portal; Python only for offline research | None | None |
| Portal | Next.js, existing | None | Separate customer front |
| Service | Existing `qip-api`, new `qip-dealdesk` | Second process for reading files | Split by engine |
| Storage | Files, event log | PostgreSQL with pgvector as a readable copy | Managed, replicated |
| Jobs | Timer and a job table | Same, in PostgreSQL | Temporal if waits span weeks and services |
| Models | Two rented vendors, three tiers | Local model for confidential files | Own hardware if cheaper for six months |
| Host | One server | Two, or Cloud Run | Existing Terraform, reviewed |
| Identity | Hosted sign-in, passkeys | Roles for an accountant | Per-company tenants |
| Secrets | Files from a store | Same | OpenBao assessed |
| Watching | Logs, outside ping, phone | Metrics product | Tracing |
| Delivery | GitHub Actions, one command | Canary | Existing pipeline |

## Where each evaluation is

| Family | Document |
|---|---|
| Vaults and identity: HashiCorp Vault, OpenBao, Azure Key Vault, AWS Secrets Manager, Google Secret Manager, Keycloak | [19](19-Identity-Architecture.md), [20](20-Secrets-Management.md) |
| Connectors: Scrapy, Playwright, Crawlee, Airbyte, dlt, Apache NiFi | [21](21-Custom-Data-Feeds.md) |
| Data platforms | [23](23-Data-Architecture.md) |
| Graph and vectors | [25](25-Knowledge-Graph.md) |
| Agent frameworks | [28](28-Agent-Orchestration.md) |
| AI methods and runtimes | [30](30-Advanced-AI.md) |
| Mathematics | [35](35-Mathematical-Intelligence.md) |
| Quantum | [36](36-Quantum-Architecture.md) |
| Delivery tools | [84](84-Autonomous-SDLC.md) |
| Clouds and hosting | [87](87-Cloud-Infrastructure.md) |
| Development helpers | [94](94-Development-Efficiency.md) |

## Triggers for the heavier things

| Technology | Adopt only when |
|---|---|
| PostgreSQL | A question needs joins the files cannot answer in a second, or a second writer exists |
| Kubernetes | Three hosts and someone paid to run them |
| Kafka or Redpanda | Over 10,000 events a second, or three independent consumers |
| Graph database | A real question of four steps |
| GPU | Yearly rental below the vendor bill it replaces |
| Second region | A signed promise of availability |
| Quantum hardware | Four conditions in [36](36-Quantum-Architecture.md) |

```mermaid
flowchart LR
  P[Problem measured] --> E{Can what we<br/>have do it?}
  E -->|yes| U[Use it]
  E -->|no| T{Trigger met?}
  T -->|no| W[Wait]
  T -->|yes| B[Two-day trial] --> D[Decision record]
```

## Overlooked by brief and blueprint

Boring tools with high value: an ordinary accounting product, a password manager, an electronic signature service used by the owner, a virtual data room from the broker, a shared folder with the accountant, a telephone. The platform connects to people through these.

## Evidence limits

Verdicts come from general knowledge, the repository's own trials and the sources in [112](112-Research-References.md). No product was benchmarked in this review. Versions and prices must be checked at adoption.
