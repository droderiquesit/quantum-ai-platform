# 79. Technology intelligence

> [Blueprint v4](README.md). Built today: dependency advisories in CI. Authority: recommends.

## Watch little, change rarely

Changing technology costs weeks. A candidate must be twice as good or remove a risk. Once a month one Researcher run covers the list below and returns at most five lines.

| Watched | How |
|---|---|
| Dependency advisories | Daily, automatic, highest priority |
| AI model releases | Provider notes; new models go through the test sets |
| GitHub, open-source projects, software frameworks | Releases of what we use |
| Cloud platforms, database technology | Price and end-of-life notices |
| Academic publications, scientific developments, quantum research | Three saved searches |
| GPU advancements | Yearly |
| Financial technology, business automation | What brokers, lenders and owned companies use |
| Industry standards | Security and accounting changes |

## Steps for a candidate

| Step | Test |
|---|---|
| Discover, verify legitimacy | Real maintainers, signed releases, age over a year |
| Validate licensing | Allowed for commercial use |
| Evaluate maturity, determine relevance | Which failing measure would move? |
| Estimate economic value, evaluate compatibility | Hours or dollars a year |
| Build isolated proof of concept, benchmark against existing technology | Two days, on our data |
| Evaluate migration expenses | Including the way back |
| Recommend adoption or rejection | One page; new crates follow ADR 0109 |
| Execute authorized migration, measure actual results | After 60 days against the estimate |

```mermaid
flowchart LR
  A[ASSESS] --> T[TRIAL] --> AD[ADOPT] --> R[RETIRE]
  A --> H[HOLD]
  T --> H
  H -->|trigger met| A
```

## Radar, 2026-12-30

| Ring | Items |
|---|---|
| ADOPT | Rust workspace, Next.js, event log in files, encrypted off-site backup, small rented models, Playwright for tests, Context7 for library facts |
| TRIAL | DuckDB for analysis, local model runner for confidential files, conformal ranges, second-vendor reader |
| ASSESS | PostgreSQL with pgvector, OpenBao, Langfuse, formal checks on money code |
| HOLD | Kubernetes, stream platforms, graph databases, GPU hosting, agent frameworks, all quantum vendors |
| RETIRE | Seven unused crates, multi-region design as a near-term plan, alerts on missing metrics |

## Failure

A package is taken over by an attacker. Exact versions, the allow-list and a seven-day wait for new releases (security fixes excepted) limit the damage.
