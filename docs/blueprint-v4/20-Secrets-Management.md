# 20. Secrets management

> [Blueprint v4](README.md). Built today: file-based secrets, Secret Manager design, no key downloads, secret scan. Authority: no agent reads a value.

## Rules in force, kept

Secrets are files mounted for one process, never environment values. No service account key is downloaded. A scan blocks commits. Agents are denied reads of key files. Never store plaintext credentials in source code, documentation, agent memory or vector databases: the registry holds a **name**, the store holds the value.

## Version A

| Need | Choice |
|---|---|
| Store | Google Secret Manager if a cloud account exists; otherwise an encrypted file opened at start by the host |
| Delivery | Memory-backed file, readable by one user |
| Use | The process that calls the provider reads it. Models and agents see only "account 7" |
| Spend limit | Set at the provider, since a leak costs money before anyone notices |
| Rotation | On staff change, on suspicion, and at least yearly; daily tokens where offered |

```mermaid
flowchart LR
  AG[Agent] -->|"use account 7"| BR[Broker process]
  BR -->|name| ST[(Secret store)]
  ST -->|value, in memory| BR
  BR -->|call, allowed hosts only| PV[Provider]
  PV --> BR -->|result without headers| AG
```

The broker is the point of the design. An injected instruction can at most ask for an allowed call to an allowed host.

## Products compared

| Product | Good at | Verdict |
|---|---|---|
| Google Secret Manager | Simple, cheap, fits existing Terraform | Adopt in cloud |
| Azure Key Vault, AWS Secrets Manager | Same, for those clouds | Hold; no use of either cloud |
| HashiCorp Vault | Dynamic short-lived credentials | Hold. A second critical server; its licence is no longer open source |
| OpenBao | Open fork of the same | Assess when three or more servers exist |

Use scoped, short-lived access wherever supported. Where a provider offers only a permanent key, the registry marks it "permanent" and it is listed monthly.

## Finding leaks

Scan on commit (built), scan of logs weekly, provider alerts to an alias, and a **decoy key** that nothing uses: any use of it means that someone is inside.

## If one leaks

Revoke first, ask later. Then rotate, read the provider's usage log, search the event log for the account name, and write it down. The order is printed in the runbook, because people under stress start with the cause. Target: revoked within 15 minutes of the alert.

## Owned companies

Each company has its own store. A shared store would let one breach take all of them, and it could not be handed over at a sale.
