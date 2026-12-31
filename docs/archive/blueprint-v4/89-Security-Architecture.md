# 89. Security architecture

> [Blueprint v4](README.md). Built today: egress design, signed images, scans, allow-list, agent guard; never deployed or attacked. Authority: the owner approves policy changes.

## What would really happen

| Threat | Way in | Main defence |
|---|---|---|
| Stolen session or phone | Phishing, loss | Passkeys, fresh touch for approvals |
| Invoice and wire fraud | Fake mail from a "seller" or "lawyer" | Call back on a known number; platform never pays |
| Prompt injection | Listing text, documents, web pages | Reader has no tools; outbound list |
| Supply chain | Poisoned package or action | Exact versions, allow-list, pinned actions, 7-day wait |
| Leaked key | Log, paste, repository | Files only, scans, spend limits |
| Data poisoning | False listings, planted documents | Labels, second source, quarantine |
| Coding agent error | Bad command | Guard, branch-only rights, no production keys in sessions |
| Insider at an owned company | Shared access | Separate stores per entity |

For a small buyer, **wire fraud at closing is the largest single loss** of all these, and it is prevented by a phone call.

```mermaid
flowchart TB
  U[Untrusted: web, mail, files] --> R[Readers<br/>no tools, no secrets]
  R --> C[(Claims)]
  C --> W[Workers<br/>computed results]
  W --> P[Proposals]
  P --> O((Owner, passkey))
  O --> X[Act, outside]
  S[(Secrets)] --> BR[Broker process]
  W -->|by account name| BR
  U -. never .-> S
  U -. never .-> O
```

## Controls asked for

| Control | Version A |
|---|---|
| Zero trust, least privilege | Each process its own user and hosts |
| Workload identity, just-in-time access | Cloud later; maintenance access opened for an hour |
| RBAC and ABAC | [19](19-Identity-Architecture.md) |
| Network segmentation | [88](88-Network-Architecture.md) |
| Encryption | Disk, transport, backup with the key held by the owner |
| Credential rotation | [20](20-Secrets-Management.md) |
| Agent isolation | One throwaway workspace per run |
| Policy enforcement | In code at the gateway and approval service |
| Prompt injection prevention | The split above. Filters are an extra, never the defence |
| Data poisoning prevention | Provenance and labels |
| Supply chain governance | Existing gates |
| Data classification | [24](24-Data-Governance.md) |
| Audit logging | Hash-chained log, copied out hourly so that an intruder cannot rewrite it |
| Backup protection, disaster recovery | One copy that the host may add to but not delete |

## Tools

CodeQL, Trivy, secret scan and dependency check exist and stay. Semgrep: hold, overlap. An outside test of the running system before the first paying customer.

## Post-quantum

Files encrypted today could be stored and opened later. Deal files have a useful life of a few years, so the exposure is small. When the libraries in use offer hybrid key exchange by default, switch it on. No own cryptography.

## Cheap repair

A compiled list of sandbox hosts for the venue login ([02](02-Existing-Architecture-Audit.md)).

## If broken into

Stop switch, revoke keys, save logs, rebuild the host from the repository, restore data, tell those affected within legal time. A printed page; practised once a year.
