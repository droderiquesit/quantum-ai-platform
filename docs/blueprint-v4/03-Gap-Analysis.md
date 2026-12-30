# 3. Gap analysis

> [Blueprint v4](README.md). Built today: findings about the current tree. Authority: none.

## Every kind of fault asked for

| Kind | Finding | Correction | Where |
|---|---|---|---|
| Missing | Everything needed to find, check, price, finance or run a company | Build a small deal desk | [46](46-Business-Acquisition-Engine.md) |
| Incorrect | A Terraform variable that appears to force the simulated venue is read by nothing. Lead and lag in time is described as cause | Wire or remove it; rename | [02](02-Existing-Architecture-Audit.md) |
| Incomplete | The API document has no response bodies; the deep brain's log is in memory by default | Schemas; refuse to start without a durable log | [103](103-API-Contracts.md) |
| Unnecessary | Seven crates that nothing uses, 18,628 lines | Delete after the owner agrees | [101](101-Architecture-Decisions.md) |
| Redundant | Four ledger types, two trial ledgers, two entity resolvers, two causal engines | One of each | [44](44-Financial-Accounting.md) |
| Overengineered | Seven regions, mesh, 32,198 lines of Terraform for zero users | Defer; one host | [87](87-Cloud-Infrastructure.md) |
| Underengineered | Real data, outcomes, backups, alerting | Do first | [107](107-Implementation-Roadmap.md) |
| Inefficient | 117,000 tokens before the first word of a session; 94.7% of tokens are repeated reading | Smaller instructions, narrower tasks | [94](94-Development-Efficiency.md) |
| Unreliable | Twelve alert policies, all switched off because no metric was ever collected | Alerts are tested by causing them | [91](91-Observability-SRE.md) |
| Unscalable | One 52,165-line file where everything meets | New work outside it | [106](106-Repository-Structure.md) |
| Financially unsustainable | $940 to $1,290 a month before any income | Start at $55 | [93](93-FinOps.md) |
| Technically unrealistic | Speed-sensitive trading from ordinary cloud hosting; quantum gains now | Removed | [36](36-Quantum-Architecture.md) |
| Insufficiently intelligent | The one model path narrates; no model reads a document | Document reading with cited claims | [31](31-Model-Routing.md) |
| Insufficiently automated | Restores, account expiry, data refresh | Scheduler | [96](96-Improvement-Scheduler.md) |
| Insufficiently governed | 102 patches and 12 decision files waiting for one person | Decision budget, one page a week | [86](86-Autonomy-Authorization.md) |
| Insufficiently adaptable | Allocator and twin accept only trading shapes | New small types | [72](72-Enterprise-Capital-Allocation.md) |

## Gaps in the brief itself

The brief is thorough and still leaves out things that decide the outcome.

| Gap | Why it matters | Answer |
|---|---|---|
| The owner's hours and skills | One person cannot source, check, buy and run companies while building a platform | Hours are priced in every decision ([73](73-Opportunity-Cost.md)) |
| The owner's own household finances | A personal guarantee reaches the home | A written loss number before any offer |
| Confidentiality agreements | They may forbid sending files to a model vendor | A flag per deal blocks it |
| Whether AI removes the company's market | A purchase lasts ten years | A standard diligence question ([51](51-Commercial-Due-Diligence.md)) |
| Licences that die with the seller | Common in trades | Checked before price |
| Credibility | Brokers screen buyers by proof of funds | Prepare the buyer file first |
| Insurance, seller non-compete, successor taxes | Small lines, large losses | [54](54-Legal-Due-Diligence.md) |
| Terms of listing sites | Crawling is barred by the largest | Email alerts the owner subscribes to |
| What happens if the owner is ill | One key person | A letter to a named person ([92](92-Disaster-Recovery.md)) |

## Assumptions rejected

1. *More agents means more intelligence.* Measured work points the other way for most tasks ([28](28-Agent-Orchestration.md)).
2. *The system can finance purchases with almost no personal money.* It can lower the cash, not the risk ([55](55-Acquisition-Financing.md)).
3. *Speed of building is the limit.* Demand and trust are the limits.
4. *Self-improvement compounds.* Without real outcomes it compounds noise.
5. *A platform can be an investor, lender finder, software company and laboratory at once.* It can become them one after another if each pays for the next.

```mermaid
flowchart LR
  NOW[Today: large, unused] --> CUT[Freeze and remove]
  CUT --> USE[One tool one person uses weekly]
  USE --> PAY[Someone else pays]
  PAY --> BUY[One company owned]
  BUY --> MORE[Everything else]
```
