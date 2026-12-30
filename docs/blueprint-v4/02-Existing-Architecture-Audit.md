# 2. Audit of the existing architecture

> [Blueprint v4](README.md). Built today: this document describes what is built. Authority: none; reading only.

## Verdict

The platform is unusually careful and unusually large, and it has never run for anyone. It holds 1,407,586 lines of Rust, 335 decision records and 1.5 million words of documentation. It has no deployment, no user, no dollar of income, no language model switched on (one hosted adapter is built, behind one gate, off by default), and one real data source in its default set. **The main fault is not a missing feature. It is that every added part has made the first real use later.**

## How to read the evidence columns

| Mark | Meaning |
|---|---|
| D | Documented capabilities: a document or decision record describes it |
| I | Implemented capabilities: code exists and something other than a test calls it |
| T | Tested capabilities: tests for it are in the tree. **This review ran 196 acceptance suites and one crate suite, not the whole workspace** |
| V | Independently verified production capabilities. **No component has this mark, because nothing has been deployed** |

Method: two read-only passes over the tree on 2026-12-30, with the counts that matter most repeated by hand. The repository's own requirement register claims 680 of 1,584 rows complete, 85 deploy-ready, 727 partial, 57 missing, 34 blocked and 1 awaiting validation. Those are its own scores. Known defects are in [document 03](03-Gap-Analysis.md).

## The system as found

```mermaid
flowchart LR
  SYN[Synthetic prices<br/>by default] --> K[qip-kernel cycle<br/>one 52,165-line file]
  FX[One real source] --> K
  K --> P[Rule panel, 30 agents,<br/>templates, model off]
  P --> R[Risk rules]
  R --> SIM[Simulated broker]
  REST[REST venue adapter:<br/>can log in, gets no orders]
  SIM --> LOG[(Event log)]
  LOG --> API[qip-api, 67 routes] --> WEB[Portal, 75 pages]
  U[Seven crates nobody calls]
```

## Classification, status and purpose

| Component | Class | Evidence | Purpose | Current status |
|---|---|---|---|---|
| Enterprise architecture | CONSOLIDATE | D | One map from goals to parts | Blueprint v14.0 plus four earlier ones; v14.0's record is still proposed |
| Business architecture | REPLACE | D | How the thing earns | Thirteen ways to earn on paper, none started |
| Product architecture | REPLACE | D | Who uses it for what | A research desk that does not exist |
| Application architecture | IMPROVE | D I T | Eight-stage decision cycle | Built around one 52,165-line file |
| Solution architecture | CONSOLIDATE | D I T | How services combine | 78 crates; seven have no dependent |
| Infrastructure architecture | DEFER | D | Run it | 32,198 lines of Terraform, never applied |
| Cloud architecture | DEFER | D | Google Cloud, seven regions | Only one environment names a project |
| Network architecture | DEFER | D | Private paths, one egress proxy | Design only |
| Data architecture | IMPROVE | D I T | Right data, right time | Bitemporal records good; default prices synthetic |
| Event-driven architecture | KEEP | D I T | Hash-chained history | Strong; the deep brain's log defaults to memory |
| Integration architecture | IMPROVE | D I T | Talk to outside systems | Seven connectors, two refused by the licence gate |
| Artificial intelligence architecture | REPLACE | D | Reading and drafting by models | One hosted adapter for narration, off by default; nothing reads documents |
| Machine learning architecture | IMPROVE | D I T | Forecast and score | Honest statistics, trained on made-up prices |
| Quantum architecture | RESEARCH | D I T | Test quantum methods fairly | Simulator with classical baselines; no vendor job |
| Agent architecture | CONSOLIDATE | D I T | Bounded roles | 31 manifests; all are fixed rules in Rust |
| Financial architecture | IMPROVE | D I T | True books | Double entry, no legal entity, four rival ledger types |
| Investment architecture | KEEP | D I T | Test strategies without fooling ourselves | Best statistics in the tree; paper only |
| Private equity architecture | ADD | none | Judge funds and companies | Only types for fund commitments |
| Business acquisition architecture | ADD | none | Find, check, price and finance a company | Absent |
| Portfolio company management architecture | ADD | none | Watch owned companies | Absent |
| Capital and financing architecture | ADD | none | Match money to deals | Splits paper capital between strategies only |
| Identity architecture | IMPROVE | D I T | Who may do what | Portal sign-in built; API uses fixed bearer tokens |
| External account architecture | ADD | D | Track every outside account | Venue registrations only |
| Security architecture | KEEP | D I T | Keep secrets and authority safe | Careful design, never exposed to a real attacker |
| Governance architecture | IMPROVE | D I T | Rules that hold | Strong rules, 102 patches waiting for the owner |
| Operational architecture | DEFER | D | Run day to day | Runbooks without a running system |
| Software development architecture | IMPROVE | D I T | Change safely | Seven required checks; 16 to 17 minutes a run |
| Continuous learning architecture | IMPROVE | D I T | Learn from outcomes | Machinery ready; no real outcomes |
| Self-evolution architecture | DEFER | D | Improve itself | Development tooling only |
| Scientific discovery architecture | IMPROVE | D I T | Hypothesis to verdict | Trial ledger and deflated Sharpe; two copies |
| Observability architecture | REPLACE | D I | See what happens | Twelve alert policies, switched off until metrics have been collected once |
| Disaster recovery architecture | IMPROVE | D T | Survive loss | Six local drills, no real restore |
| Economic sustainability | REPLACE | D | Cost less than it earns | $940 to $1,290 a month planned for the first tranche, against no income |
| Mobile management architecture | IMPROVE | D I T | Run it from a phone | 75-page web portal, no single approval inbox |

## Strengths, weaknesses and missing capabilities

| Component | Strengths | Weaknesses | Missing capabilities |
|---|---|---|---|
| Enterprise architecture | v14.0 is clear and honest | Five versions; readers cannot tell which governs | One accepted record |
| Business architecture | Kill rules per line of income | No customer has been asked | Demand evidence, acquisition line |
| Product architecture | Non-goals stated | Aimed at staff the owner does not have | A first user |
| Application architecture | Replayable, stage by stage | One file with 977 methods touches everything | Seams for a second product |
| Solution architecture | Inward-only dependencies | 18,628 unused lines in seven crates | A rule that deletes unused crates |
| Infrastructure architecture | Reviewed, policy-checked | Sized for a bank | A single small host profile |
| Cloud architecture | No downloaded keys | One vendor, high floor cost | An exit path |
| Network architecture | One outbound path | Never tried | Proof on one host |
| Data architecture | Knowable-time records | One real source by default | Real data |
| Event-driven architecture | Tamper-evident replay | Memory default in one process | Durable default, refusal otherwise |
| Integration architecture | Licence gate before use | Eight placeholder sources | Email and document intake |
| Artificial intelligence architecture | Provider types and budgets exist | Nothing calls them | A gateway with one real job |
| Machine learning architecture | Beats-baseline rule | No live labels | Outcomes |
| Quantum architecture | Always runs a baseline | Two unused crates around it | Nothing needed now |
| Agent architecture | Permissions in manifests | The word agent hides fixed rules | Roles that need a model |
| Financial architecture | `Decimal`, double entry | No entity, close or consolidation | Entity key, chart of accounts |
| Investment architecture | Deflated Sharpe, trial counting | Evidence on synthetic prices | Real paper record |
| Private equity architecture | None | Names suggest more than exists | Everything in [document 66](66-Private-Equity-Fund-Investing.md) |
| Business acquisition architecture | None | None built | Documents 46 to 61 |
| Portfolio company management architecture | None | None built | [Document 62](62-Portfolio-Company-Operations.md) |
| Capital and financing architecture | Allocator discipline | Trading fields baked in | Debt model |
| Identity architecture | Roles per route | Tokens are long-lived | Short sessions, step-up for approvals |
| External account architecture | Refuses licence problems | Two signup scripts, one never run | Registry |
| Security architecture | Guard hook, signed images, allow-list | One path past the paper boundary, below | An independent test |
| Governance architecture | Owner decisions written down | Decisions queue faster than one person clears them | A decision budget |
| Operational architecture | Runbooks | Written before operation | A first incident |
| Software development architecture | Evidence rule, mutation tests | 689,000 lines of tests to carry | Fast path for small changes |
| Continuous learning architecture | Frozen champion comparison | Learns from invented data | Outcome feed |
| Self-evolution architecture | Tested-change lock in v14.0 | Would amplify today's sprawl | A measure of value per change |
| Scientific discovery architecture | Negative results kept | Two trial ledgers can disagree | One registry |
| Observability architecture | Objectives defined | Alerts could never fire | Metrics that exist |
| Disaster recovery architecture | Drill scripts | Central plane keeps nothing durable | One restore from cold |
| Economic sustainability | Cost router | Building costs unmeasured against value | Monthly value report |
| Mobile management architecture | Kill switch on every page | Too many pages for a thumb | Inbox, notifications |

## Dependencies and integration

| Component | Technical dependencies | Business dependencies | Integration requirements |
|---|---|---|---|
| Enterprise architecture | None | Owner's acceptance | Links from every document |
| Business architecture | Books | Doors 1 and 2 | Payment provider |
| Product architecture | Portal | One user, the owner | Email |
| Application architecture | Kernel, event log | Paper boundary | Ports only |
| Solution architecture | Cargo workspace | None | Typed interfaces |
| Infrastructure architecture | Terraform, Docker | Monthly budget | One host |
| Cloud architecture | Google Cloud | Billing account | Workload identity |
| Network architecture | Envoy | None | Allowed host list |
| Data architecture | Event log, storage | Licences | Connectors |
| Event-driven architecture | Hashing, storage | Audit need | All writers |
| Integration architecture | HTTP client, proxy | Terms of each provider | Account registry |
| Artificial intelligence architecture | Gateway | Model budget | Provider keys |
| Machine learning architecture | Features, outcomes | A question worth answering | Trial registry |
| Quantum architecture | Simulator | None | None |
| Agent architecture | Runtime, gateway | Owner's limits | Tools by manifest |
| Financial architecture | Ledger | Entity, accountant | Bank and accounting exports |
| Investment architecture | Data, risk | Door 3 for real money | Broker sandbox |
| Private equity architecture | Model arithmetic | Eligibility | Documents |
| Business acquisition architecture | Event log, gateway | Lawyer, accountant, lender | Email, files |
| Portfolio company management architecture | Entity key | An owned company | Accounting read access |
| Capital and financing architecture | Ledger, model | Lenders | Rate and rule sources |
| Identity architecture | Sign-in provider | None | Portal, API |
| External account architecture | Secret store | Owner's identity | Mailbox |
| Security architecture | All | Insurance later | All |
| Governance architecture | Event log | Owner's time | Portal |
| Operational architecture | Monitoring | On-call person: the owner | Phone |
| Software development architecture | GitHub | Subscription | CI |
| Continuous learning architecture | Outcomes | Time | Event log |
| Self-evolution architecture | CI, guard | Budget | GitHub |
| Scientific discovery architecture | Trial registry | Patience | Data |
| Observability architecture | Metrics endpoint | None | Phone alerts |
| Disaster recovery architecture | Backups | Second provider | Object storage |
| Economic sustainability | Cost records | Income | Books |
| Mobile management architecture | Portal, API | Owner's habits | Push service |

## Limits and failure

| Component | Performance limitations | Scalability constraints | Failure conditions |
|---|---|---|---|
| Enterprise architecture | Slow to read | One reader | Two documents disagree |
| Business architecture | Owner's hours | Owner's hours | Nobody buys |
| Product architecture | 75 pages | One role | Owner stops opening it |
| Application architecture | One cycle at a time | Kernel file size | A change in one place breaks another |
| Solution architecture | Long compile | 78 crates | Unused code is mistaken for a feature |
| Infrastructure architecture | Unknown, never run | Cost | First apply fails |
| Cloud architecture | Unknown | Quotas | Billing or account lock |
| Network architecture | Proxy adds a hop | One proxy a process | Proxy down, no data |
| Data architecture | Fine at this size | Bounded sets | Wrong timestamp |
| Event-driven architecture | Single writer | File per process | Chain broken, writes stop |
| Integration architecture | Provider limits | One connector a source | Provider changes a field |
| Artificial intelligence architecture | Seconds a call | Budget | Invented figure accepted |
| Machine learning architecture | Small models | Labels | Drift unnoticed |
| Quantum architecture | 24 simulated qubits | Doubling per qubit | A result quoted without its baseline |
| Agent architecture | Fast, being rules | Attention | Role without an owner |
| Financial architecture | Fine | No entities | Books do not balance |
| Investment architecture | Fine | Capacity of the edge | Overfitting |
| Private equity architecture | n/a | n/a | n/a, absent |
| Business acquisition architecture | n/a | Owner's calls a week | A bad purchase |
| Portfolio company management architecture | n/a | Entities | Mixed records |
| Capital and financing architecture | n/a | n/a | Debt too large |
| Identity architecture | Fine | One user | Lost phone |
| External account architecture | n/a | Dozens | Expiry unnoticed |
| Security architecture | Checks cost minutes | Fine | Secret leaks |
| Governance architecture | Owner's reading | One approver | Rubber-stamping |
| Operational architecture | n/a | One person | Nobody awake |
| Software development architecture | 17-minute gate | Token cost | Green but wrong |
| Continuous learning architecture | Slow truth | Outcomes a month | Learns noise |
| Self-evolution architecture | n/a | Review | Weakens a safeguard |
| Scientific discovery architecture | Fine | Trials | Peeking |
| Observability architecture | n/a | Fine | Silent failure |
| Disaster recovery architecture | Unmeasured | Fine | Backup cannot be read |
| Economic sustainability | n/a | n/a | Money runs out |
| Mobile management architecture | Page weight | Fine | Alert missed |

## Money, security, alternatives and action

Expenses are what a component costs or would cost each month, from the deployment brief or [document 93](93-FinOps.md). "Time" means that the cost is the owner's and the coding agents' time.

| Component | Economic contribution | Operating expenses | Security considerations | Alternatives | Recommended improvements | Priority |
|---|---|---|---|---|---|---|
| Enterprise architecture | None directly | Time | None | One page | Accept or reject this set in one decision | 1 |
| Business architecture | None yet | Time | Honest claims | Employment | Talk to ten buyers | 1 |
| Product architecture | None | Time | Roles | Spreadsheet | Build for one person | 1 |
| Application architecture | None | Time | Paper boundary | Smaller kernel | Freeze; split only when touched | 3 |
| Solution architecture | Negative while unused | Time | Smaller surface | Fewer crates | Remove the seven | 2 |
| Infrastructure architecture | None | $940 to $1,290 if applied | Many permissions | One $10 server | Defer | 4 |
| Cloud architecture | None | As above | Vendor lock | Any Linux host | Defer | 4 |
| Network architecture | None | Included | Good default | Host firewall | Keep the proxy idea | 4 |
| Data architecture | Enables all | Under $50 | Licences | Spreadsheets | Real data first | 1 |
| Event-driven architecture | Trust | Cents | Tamper-evident | Database audit table | Durable default | 1 |
| Integration architecture | Enables all | Under $20 | Untrusted input | Manual entry | Email intake | 1 |
| Artificial intelligence architecture | High if it reads documents | $5 to $100 | Injection | Manual reading | One gateway, one job | 1 |
| Machine learning architecture | Unproven | Cents | Poisoning | Averages | Wait for labels | 3 |
| Quantum architecture | None | Zero | Isolated | Classical solvers | Freeze | 5 |
| Agent architecture | Low | Zero | Authority | Plain services | Rename and merge | 2 |
| Financial architecture | Required | Cents | Integrity | Accounting product | Entity key | 1 |
| Investment architecture | Unproven | Cents | Paper only | Index fund | Real paper record | 3 |
| Private equity architecture | Low now | Cents | Eligibility | Adviser | Small evaluator later | 4 |
| Business acquisition architecture | Highest | $5 to $150 | Confidential files | Broker plus spreadsheet | Build first | 1 |
| Portfolio company management architecture | High later | $50 up | Entity separation | Accounting product | After a purchase | 4 |
| Capital and financing architecture | High | Cents | Personal data | Banker's sheet | With valuation | 2 |
| Identity architecture | Protective | Free tier | Core | Hosted sign-in | Short sessions | 2 |
| External account architecture | Saves losses | Cents | Core | Password manager | Registry | 2 |
| Security architecture | Protective | Free tools | Core | None | Harden the venue login; outside test | 2 |
| Governance architecture | Protective | Time | Core | None | Batch the queue | 2 |
| Operational architecture | None | Time | Access | None | Trim to one host | 3 |
| Software development architecture | Enables all | Subscription | Supply chain | None | Faster small changes | 2 |
| Continuous learning architecture | Later | Cents | Poisoning | Quarterly review | Feed real outcomes | 3 |
| Self-evolution architecture | Unproven | Tokens | Highest | Owner asks for changes | Bug repair only | 4 |
| Scientific discovery architecture | Avoids losses | Cents | Holdout access | Notebook | One registry | 2 |
| Observability architecture | Protective | Free | Log contents | Uptime ping | Five alerts that fire | 2 |
| Disaster recovery architecture | Protective | $2 | Backup keys | None | Restore drill | 2 |
| Economic sustainability | The point | n/a | None | None | Monthly page | 1 |
| Mobile management architecture | Saves time | Free tier | Approval strength | Email | Inbox | 2 |

## The paper-trading boundary, checked

The boundary is the most important promise in the repository, so its weakest-looking path was followed to the end. **It holds on that path: the trading loop can hand orders only to the simulator.** Other order routes were not traced by hand; the repository's own test `order_placement_paths` lists them. What was found:

| Step | Fact in the code |
|---|---|
| A paper node accepts `QIP_VENUE_ADAPTER=rest` with an endpoint, a credential, an account and an acknowledgement equal to the endpoint | `backend/crates/apps/qip-edge-node/src/venue.rs` |
| It then opens a socket, signs in and sends a heartbeat. Nothing can tell a sandbox host from a real one | Same file and `gateway.rs`, which say so openly |
| The gateway calls itself simulated whatever the address, so checks that ask that question do not stop it | `gateway.rs` |
| **The trading loop accepts only the simulated gateway, by type,** and start-up refuses a price feed together with the REST gateway | `pass.rs`, `gateway.rs` |
| A test holds this | `a_rest_gateway_cannot_reach_the_pass_path_although_it_reports_itself_simulated` |

So one barrier does the work here, and it is a strong one. The remaining weakness is that a paper process can hold a session at a real venue, and that a later change which gives the loop a wider type would find no second barrier. A compiled list of sandbox hosts would add one. The Terraform variable `venue_adapter_type`, which looks like such a barrier, is read by no resource.

An earlier draft of this audit called this an open gap. Reading the loop and its test showed that it is not. The correction is recorded because a review should show its own errors.

## What is good and should not be lost

The hash-chained event log, bitemporal records, the evidence rule, deflated Sharpe with counted trials, the licence gate, the expected shortfall limit that can fire, honest names for limits not yet met, and the habit of recording negative results. Few commercial systems have all of these.
