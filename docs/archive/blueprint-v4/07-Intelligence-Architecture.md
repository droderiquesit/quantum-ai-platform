# 7. Intelligence architecture

> [Blueprint v4](README.md). Built today: parts, see the status column. Authority: advises only.

## View taken

"Intelligence" here means one thing: **decisions get better in a way that can be counted.** Thirty kinds are named in the brief. Most are the same machinery asked different questions. So there are five mechanisms, and thirty uses of them.

| Mechanism | What it is |
|---|---|
| M1 Claims | Facts with source, time, label and confidence ([25](25-Knowledge-Graph.md)) |
| M2 Forecast log | Every prediction with a probability, a date and a later score |
| M3 Models of cause and scenario | Written assumptions, arithmetic, stress |
| M4 Challenge | An independent attempt to prove the conclusion wrong |
| M5 Choice | Options, value, cost, and doing nothing |

```mermaid
flowchart LR
  M1[Claims] --> M3[Cause and scenario]
  M3 --> M5[Choice]
  M4[Challenge] --> M5
  M5 --> ACT[Decision or no action]
  ACT --> M2[Forecast log]
  M2 -->|scores| M1
  M2 -->|calibration| M4
```

## The thirty capabilities: purpose and implementation

Priority: 1 now, 2 in the first year, 3 after a purchase or steady income, 4 research.

| # | Capability | Purpose | Practical implementation | Available technologies | Priority |
|---:|---|---|---|---|---:|
| 1 | Metacognition | Know when not to trust itself | Calibration by topic, abstain rule ([08](08-Metacognition.md)) | Brier score, conformal intervals | 1 |
| 2 | Causal intelligence | Tell cause from coincidence | Written graph, held-back groups ([09](09-Causal-Intelligence.md)) | DoWhy for research, own arithmetic | 2 |
| 3 | Counterfactual intelligence | Learn from paths not taken | Shadow records of rejected options ([10](10-Counterfactual-Intelligence.md)) | Event log | 1 |
| 4 | World models | Consistent assumptions about rates, prices, demand | One table of scenarios, versioned ([11](11-World-Models.md)) | Existing `qip-world` types | 2 |
| 5 | Economic intelligence | Know the conditions a deal must survive | Official series, one page a month | Public statistics | 2 |
| 6 | Strategic intelligence | Choose where to compete | Quarterly build, buy, stop review ([12](12-Strategic-Intelligence.md)) | Model drafting, owner choice | 2 |
| 7 | Temporal intelligence | Never use tomorrow's facts today | Four clocks on each record ([23](23-Data-Architecture.md)) | Bitemporal storage, built | 1 |
| 8 | Epistemic intelligence | Separate fact, estimate, guess | Claim labels | Typed records | 1 |
| 9 | Collective intelligence | Combine independent views | Weighted average of scored forecasters ([13](13-Collective-Intelligence.md)) | Statistics | 3 |
| 10 | Swarm intelligence | Search many options | Parallel search inside a budget, then one judge | Queue | 4 |
| 11 | Creative intelligence | Produce new options | Generate many, filter by rules | Large model | 3 |
| 12 | Inventive intelligence | Combine known parts into products | Problem list crossed with owned tools | Large model, patent search | 4 |
| 13 | Analogical reasoning | Use similar past cases | Nearest closed deals, differences listed | Embeddings or filters | 2 |
| 14 | Behavioral intelligence | See bias in ourselves and sellers | Decision journal, walk-away lock | Checklists | 1 |
| 15 | Geospatial intelligence | Judge territory, competitors, drive time | Counts by county, travel time | Census data, open maps | 3 |
| 16 | Computational intelligence | Pick the cheapest method that works | Router: rule, statistic, small model, large | [31](31-Model-Routing.md) | 1 |
| 17 | Scientific intelligence | Honest tests | Trial registry ([33](33-Scientific-Discovery.md)) | Built, needs one copy | 1 |
| 18 | Organizational intelligence | Who does what inside a target | Role and dependency map ([52](52-Operational-Due-Diligence.md)) | Interviews, documents | 2 |
| 19 | Regulatory intelligence | Know rules and when they change | Rule table with check dates | Official sites | 1 |
| 20 | Opportunity intelligence | Rank what to look at next | Screens and expected value | [48](48-Business-Discovery.md) | 1 |
| 21 | Adaptive intelligence | Change rules when evidence changes | Champion and challenger, 90-day comparison | Built for models | 2 |
| 22 | Financial intelligence | Truth about cash | Books, cover ratio, runway | Ledger, deal model | 1 |
| 23 | Competitive intelligence | Know who else serves the customer | Ten competitors per deal, with prices | Public pages, calls | 2 |
| 24 | Business intelligence | See a company's month on one page | Read-only accounting feed | Accounting exports | 3 |
| 25 | Entrepreneurial intelligence | Spot what customers would pay for | Problem list from tickets and quotes ([63](63-Business-Scaling.md)) | Text classification | 3 |
| 26 | Negotiation intelligence | Prepare the owner | One-page brief ([59](59-Negotiation-Intelligence.md)) | Large model, checked facts | 2 |
| 27 | Operational intelligence | Find the bottleneck | Measured steps in one workflow | Process notes | 3 |
| 28 | Capital allocation intelligence | Compare unlike uses of money | One scale ([72](72-Enterprise-Capital-Allocation.md)) | Arithmetic | 2 |
| 29 | Corporate development intelligence | Know the next add-on early | Watch list per owned company | [64](64-Mergers-and-Acquisitions.md) | 3 |
| 30 | Business transformation intelligence | Improve without breaking | One change at a time, measured ([60](60-Business-Transformation.md)) | Baselines | 3 |

## Data, benefit, limits, cost and proof

Operating expense is the extra monthly cost at Version A volume. It is an estimate.

| # | Capability | Data requirements and dependencies | Expected benefit | Limitations | Operating expenses | Validation methodology |
|---:|---|---|---|---|---|---|
| 1 | Metacognition | Scored forecasts; M2 | Fewer confident errors | Needs about 50 scored items a topic | $0 | Reliability table by topic |
| 2 | Causal intelligence | Interventions; M3 | Stops wasted projects | Small samples | $0 | Held-back group agrees |
| 3 | Counterfactual intelligence | Rejected options; log | Tunes knock-out rules | Outcome often unknown | $1 | Share of rejects later traced |
| 4 | World models | Series, assumptions | Same assumptions everywhere | Always wrong in detail | $0 | Range contained the outcome |
| 5 | Economic intelligence | Official statistics | Better stress cases | Late, revised | $0 | Used in a decision, or stopped |
| 6 | Strategic intelligence | All reports | Focus | Opinion | $2 | Kill decisions kept to |
| 7 | Temporal intelligence | Four times per record | Honest tests | More storage | $0 | Leak test |
| 8 | Epistemic intelligence | Source links | Trustworthy memos | Labelling effort | $0 | Sample audit of 50 claims |
| 9 | Collective intelligence | Several forecasters; 1 | Steadier forecasts | Shared errors | $3 | Beats best single member |
| 10 | Swarm intelligence | Budget; 16 | Wider search | Cost, duplicates | $10 | Beats one agent at equal spend |
| 11 | Creative intelligence | Problem list | More options | Mostly noise | $2 | Ideas reaching a paid test |
| 12 | Inventive intelligence | Patents, tools | New products | Rare | $5 | Same |
| 13 | Analogical reasoning | Closed deals | Faster screening | Misleading likeness | $1 | Predicts verdict better than base rate |
| 14 | Behavioral intelligence | Journal | Avoids overpaying | Needs honesty | $0 | Walk-away price kept |
| 15 | Geospatial intelligence | Census, addresses | Route and market size | Coarse | $0 | Estimate against real jobs |
| 16 | Computational intelligence | Task results | Lower spend | Needs test sets | saves | Cost per accepted answer |
| 17 | Scientific intelligence | Registered trials | Avoids false finds | Slow | $0 | Replication rate |
| 18 | Organizational intelligence | Payroll, interviews | Finds key-person risk | Access late | $1 | Compared after 6 months owned |
| 19 | Regulatory intelligence | Official text | Avoids illegal acts | Not legal advice | $1 | Counsel finds nothing new |
| 20 | Opportunity intelligence | Listings | Owner reads the right five | Biased to what is listed | $3 | Hit rate of owner's calls |
| 21 | Adaptive intelligence | Outcomes; 17 | Keeps pace | Can chase noise | $0 | Challenger wins on fresh data |
| 22 | Financial intelligence | Bank and ledger | Survival | Input quality | $0 | Reconciles to the cent |
| 23 | Competitive intelligence | Public pages | Real price position | Dated | $2 | Customer calls confirm |
| 24 | Business intelligence | Company books; owned company | Early warning | Clean books needed | $5 | Alert came before the problem |
| 25 | Entrepreneurial intelligence | Tickets, lost quotes | Next product | Small numbers | $1 | Three paid orders |
| 26 | Negotiation intelligence | Deal facts | Better terms | Owner's skill dominates | $1 | Terms against opening position |
| 27 | Operational intelligence | Timings | Capacity | Observation changes behaviour | $0 | Output per bottleneck hour |
| 28 | Capital allocation intelligence | All proposals; 22 | Avoids poor uses | Rough numbers | $0 | Yearly review against bills |
| 29 | Corporate development intelligence | Local companies | First call | Slow | $1 | Conversations started |
| 30 | Business transformation intelligence | Baselines; 2 | Real gains | Few at once | $1 | Measured against baseline |

## What the platform must always be able to say

| Question | Where the answer is kept |
|---|---|
| What it knows | Verified claims |
| What it does not know, what information is missing | Open questions attached to each decision, with a value |
| What it incorrectly believes | Claims later contradicted; monthly count |
| What it needs to learn, what additional intelligence would create value | Ranked question list ([22](22-Value-of-Information.md)) |
| Where confidence is unjustified | Calibration table by topic |
| What capabilities it lacks | Failed tasks grouped by cause |
| What opportunities it is missing | Checks on rejected options |
| Which assumptions are becoming obsolete | Claims past their check date |
| Which resources are being wasted | Spend with no decision attached |
| When independent validation is necessary | Money, law, health, or a claim that changes the verdict |
| When it should abstain | [Document 08](08-Metacognition.md) |

## Limits

These are records and rules around ordinary models. They do not make the platform aware of anything. The gain is that errors become visible early and cheaply.
