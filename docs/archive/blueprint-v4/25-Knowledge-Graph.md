# 25. Knowledge graph

> [Blueprint v4](README.md). Built today: in-process graph; no store. Authority: writes by code, not by models.

## The unit is a claim

A claim is one statement with its source, its time and its label. The graph is simply claims joined by the things they mention.

| Field | Example |
|---|---|
| Subject, predicate, value | Company 14, revenue 2025, 2,400,000 USD |
| Label | seller-reported, independently verified, estimated, platform assumption |
| Source | File hash, page 7 |
| Four times | [Document 23](23-Data-Architecture.md) |
| Confidence | From the source type's record, not from a model |
| Supersedes | Earlier claim, if any |

Labels keep verified facts apart from hypotheses and predictions. A label can rise only through a named check. **Repeating a claim never makes it more certain.**

## What is represented

| Group | Things |
|---|---|
| Deal | Companies, business owners, acquisitions, opportunities, lenders, investors |
| Market | Industries, customers, suppliers, competitors, markets, supply chains, corporate relationships |
| World | Countries, governments, economic indicators, technologies, financial instruments |
| Ourselves | Strategies, software components, research findings |

Version A fills only the first group and the last. The others arrive with a question that needs them.

```mermaid
erDiagram
  ENTITY ||--o{ CLAIM : "is subject of"
  SOURCE ||--o{ CLAIM : supports
  CLAIM ||--o{ CLAIM : supersedes
  CLAIM ||--o{ CLAIM : contradicts
  DECISION }o--o{ CLAIM : "rested on"
  ENTITY ||--o{ RELATION : "starts at"
  ENTITY ||--o{ RELATION : "ends at"
```

## Questions it must answer

1. Which claims does this verdict rest on, and which are only the seller's word?
2. Which other listings share this owner, address or phone?
3. What did we believe on 1 March?
4. Which decisions used a source that later proved wrong?

All four are ordinary joins with one or two steps. So no graph database is needed.

## Tools

| Tool | Verdict |
|---|---|
| Files and the in-process graph | Adopt for A |
| PostgreSQL with pgvector | Adopt for B: joins and similarity in one place |
| Neo4j, Memgraph | Hold. Trigger: a real question needing four or more steps |
| Qdrant, Milvus | Hold. Trigger: over five million vectors |
| Hybrid retrieval | Adopt: exact filters first, then words, then similarity |
| Graph-based retrieval | Trial, for "everything about this owner" |
| Retrieval-augmented generation | Adopt, with the rule that each sentence cites a claim or is dropped |

## Privacy and access

Claims from a confidential file inherit its class and expiry. A query without a deal or entity key returns public claims only.

## Failure

Two things merged wrongly is worse than two left apart, because the mix looks plausible. Merges are events, can be undone, and need two independent matching keys. Poisoned text can at most create a claim labelled with its poor source.
