# 4. Enterprise architecture

> [Blueprint v4](README.md). Built today: the trading and research half. Authority: per component.

## One page

```mermaid
flowchart TB
  OWNER((Owner<br/>phone))
  subgraph Decide[Decide]
    INBOX[Approval inbox]
    ALLOC[Capital allocation]
    CHAL[Independent challenge]
  end
  subgraph Engines[Engines]
    DEAL[Deal desk]
    RES[Investment research]
    PROD[Products and revenue]
    OPS[Company operations]
  end
  subgraph Ground[Common ground]
    LOG[(Event log)]
    BOOKS[(Books by entity)]
    KNOW[(Claims and memory)]
    RISK[Risk rules]
    GATE[Model gateway]
    ACC[Account registry]
  end
  SRC[Outside sources] --> ACC --> KNOW
  KNOW --> DEAL & RES & PROD & OPS
  DEAL & RES & PROD & OPS --> CHAL --> ALLOC --> INBOX --> OWNER
  RISK -. can stop .-> Engines
  Engines --> LOG
  BOOKS --> ALLOC
  GATE -. reads and drafts .-> Engines
```

Four engines share one ground. An engine may read common ground and write proposals. Only the owner turns a proposal into an outside act.

## Layers

| Layer | Owns | Existing part reused | New |
|---|---|---|---|
| Purpose | Mission, limits | v14.0 §44 and §45 | Acquisition mission, if accepted |
| Business | Lines of income, companies | v14.0 §47 | [70](70-Business-Creation.md), [62](62-Portfolio-Company-Operations.md) |
| Capability | What it can do | Register | [06](06-Business-Capabilities.md) |
| Application | Services | `qip-*` crates | `qip-dealdesk` |
| Data | Events, claims, books | `qip-events`, `qip-ledgerd` | Claims, entity key |
| Technology | Hosts, models | Containers | One small host |

## Rules that hold it together

1. One writer for each fact. If two records can disagree, one of them is removed.
2. The dependency direction stays: libraries, services, runtime, applications.
3. The deal desk does not touch the kernel. The kernel is for trading decisions and is already too large.
4. A part with no caller for 90 days is a removal candidate.
5. Every part has an owner decision that created it and a test that it is still needed.

## Compared with a normal company

Large firms separate these layers because hundreds of people share them. Here one person does. So the layers exist as folders, types and rules. They are not teams, networks or approval boards.
