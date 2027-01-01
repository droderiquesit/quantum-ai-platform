# Algorik quality requirements

Status: draft, 2027-01-01. Every target below is a **design target** from `docs/blueprint-v4.md` unless marked otherwise. **Nothing has been measured**, because nothing is deployed. A target here is a proposal until the owner accepts it; only work that depends on a disputed value waits for it.

Scope is the Solo profile in Google Cloud. Design loads come from blueprint §38.6. Windows are 30 days, rolling.

| ID | Quality | Requirement and workload | Target | How it is checked | Applies to | Source |
|---|---|---|---|---|---|---|
| `NFR-01` | Availability, reads | Successful valid reads ÷ valid reads | 99.5% | Probe from outside the platform | `COMMAND`, `PLATFORM` | `SLO-01` |
| `NFR-02` | Availability, effects | Effects done inside their window ÷ effects warranted | 99.0% | Warrant and receipt records | `EFFECT` | `SLO-03` |
| `NFR-03` | Response time | Reads at 20 a second, 95th percentile | 300 ms cached, 2 s uncached | Load test, then live traces | `COMMAND` | `SLO-02` |
| `NFR-04` | Response time, control | Policy and risk answers at 20 a second; reservations at 50 a second; warrants at 1 a second, 95th percentile | 100 ms; 20 ms; 1 s from final approval | Load test with real concurrency | `AUTH` | §38.6, `SLO-05` |
| `NFR-05` | Halt | Time for effects to stop; time for all components to confirm | 5 s; 60 s; no misses | Monthly drill, part of it with messaging down | `AUTH`, `EFFECT`, all | `SLO-04`, `CTL` G.2 |
| `NFR-06` | Concurrency | Simultaneous use of the same warrant, budget, limit or record | Exactly one wins; totals never exceed the bound | Concurrent test on the real store, not a mock | `AUTH`, `EFFECT`, `LEDGER` | §45.5, §45.9 |
| `NFR-07` | Consistency | State and its outgoing message are written together; balances are derived | No difference after an injected crash at each step | Fault injection | All that write | §6.4 |
| `NFR-08` | Data freshness | Hourly checks where every critical source is within its bound | 99% | Timestamps in records | `EVIDENCE`, `INVEST` | `SLO-08` |
| `NFR-09` | Point in time | A read for a past decision returns only what was knowable then | 0 leaks | Leakage test per feature, with planted future data | `MEMORY`, `INVEST`, `BELIEF` | `INV-05`, §45.4 |
| `NFR-10` | Reproducibility | Decisions and experiments rebuilt from records | 100% of a monthly random sample | Replay and compare | `LAB`, `BELIEF`, `ASSURE` | `SLO-18` |
| `NFR-11` | Auditability | Every decision, refusal and halt leaves a record nobody can alter unseen | One changed byte is detected within a day | Chain check against an outside witness | All; held by `ASSURE` | §39.2 |
| `NFR-12` | Access control | Least privilege by component; nobody approves their own work | 0 successful attempts in the probe suite | Daily negative tests | All | `INV-07`, App. G |
| `NFR-13` | Isolation | One company's data from another's identity; laboratory to live systems | 0 reachable paths | Daily probes of forbidden paths | `OPERATE`, `LAB`, `PLATFORM` | `INV-04`, `INV-12` |
| `NFR-14` | Privacy and retention | Each data class has a purpose, a period and a deletion proof | No record past its period without a hold | Retention report | `EVIDENCE`, `MEMORY` | ch. 13, 33 |
| `NFR-15` | Secrets | Secrets never in prompts, logs, memory, code or traces | 0 planted canaries found | Canary scan, every release and daily | All | `INV-11` |
| `NFR-16` | Accessibility | Every screen at 200% text, with a screen reader, on a narrow phone; color never alone. WCAG 2.2 AA | All screens | Automated scan plus a person's walk-through | `COMMAND`, `AUTH` | §41; §61.11 |
| `NFR-17` | Honest display | Each figure shows its age, source and whether it is paper, simulated or partial | 100% of figures | Screen tests, including offline | `COMMAND` | `XP-01` |
| `NFR-18` | Model quality | Each route is chosen by a sealed evaluation against a simpler baseline | Set per route; **unknown** until tests run (`UNK-20`) | Sealed evaluation | `INQUIRY`, `EVOLVE` | ch. 15 |
| `NFR-19` | Calibration | Stated against observed frequency, 30 or more resolved forecasts per domain | 10 points or less | Proper scoring rules | `BELIEF` | `SLO-11` |
| `NFR-20` | Work limits | Agent runs ending inside their budget; runs past a hard budget | 95%; 0 | Budget records | `INQUIRY`, `AUTH` | `SLO-12` |
| `NFR-21` | Cost | Months inside the ceiling; forecast error | 100%; 10%. The ceiling itself is **unset** | Provider invoices | `ALLOC`, all | `SLO-16` |
| `NFR-22` | Observability cost | Share of the ceiling spent on monitoring | 8% or less | Invoices | `PLATFORM` | §38.8 |
| `NFR-23` | Recovery point | Authority and core records; stored evidence; audit archive | 5 minutes; zero; zero | Restore test | `PLATFORM`, `ASSURE` | §39.2 |
| `NFR-24` | Recovery time | Authority; core; stateless services; evidence | 4 h; 8 h; 30 min; 24 h | Quarterly full restore, timed | `PLATFORM`, `ASSURE` | §39.2, `SLO-15` |
| `NFR-25` | Rollback | A bad release is undone | 5 minutes | Drill on each release path | `EVOLVE`, `EFFECT` | §39.2 |
| `NFR-26` | Backups | Scheduled backups completed and verified | 100% | Independent check | `PLATFORM` | `SLO-14` |
| `NFR-27` | Money accuracy | Exact decimal money; debits equal credits per currency; bank matched by 10:00 | 0 unbalanced entries; 95% of days; 0 unexplained breaks over 3 business days | Ledger checks | `LEDGER` | `SLO-06`, `SLO-07`, `BR-01` |
| `NFR-28` | Urgent alerts | Delivered to the device | 99% in 30 s, and by two independent channels in 5 min for Severity 1 | Drill | `COMMAND` | `SLO-13`, `XP-03` |
| `NFR-29` | Change safety | Changes that cause an incident or rollback | 15% or less | Change and incident records | `EVOLVE` | `SLO-17` |
| `NFR-30` | Operability | Each alert has an owner and a runbook that works from a phone; alerts without action are fixed or removed | At most 2 idle firings a month per alert | Monthly review | `PLATFORM` | §38.7 |
| `NFR-31` | Supply chain | Every running image traces to reviewed source and a bill of materials | 100% | Admission check | `EVOLVE`, `PLATFORM` | ch. 23 |
| `NFR-32` | Scalability | Headroom over expected peak before a larger profile is needed | About 10 times for reads | Load test | `PLATFORM` | §38.6 |
| `NFR-33` | Portability | A full rebuild from version control, backups and offline keys in an empty organization | Succeeds | Annual rehearsal | `PLATFORM` | §5.9 |
| `NFR-34` | Halt, regions | A halt reaches a connected region and new orders are refused, 99.9th percentile | 2 s | Monthly drill, simulated venues | `REGION`, `EXECUTE` | `SLO-19` |
| `NFR-35` | Fast path | Wire in to wire out on recorded peak load, 99th percentile, where such a path runs | 50 µs | Replay on the target machine | `REFLEX` | `SLO-20` |
| `NFR-36` | Regional plan | From event to a plan inside one region, 99th percentile; links between regions are measured apart | 50 ms | Replay with real network delay | `PLANS`, `REGION` | `SLO-21` |
| `NFR-37` | Position agreement | Accounts with no unexplained difference, checked each hour | 100%; a miss stops the account | Four-view comparison | `EXECUTE` | `SLO-22` |
| `NFR-38` | Unknown orders | Orders without an answer are acknowledged, filled, refused or cancelled within 60 s, and never sent again | 99.9% | Fault injection in the simulated venue | `EXECUTE` | `SLO-23` |
| `NFR-39` | Region alone | Drills where a cut-off region behaves as written | 100% | Monthly drill | `REGION`, `ASSURE` | `SLO-24` |
| `NFR-40` | Notices on the phone | Shown within 15 s | 99% over 30 days | Device receipts | `MOBILE` | `SLO-25` |
| `NFR-41` | Linked windows | All linked panels follow a selection, 75th percentile | 300 ms | Browser measurement | `SHELL` | `SLO-26` |
| `NFR-42` | Helper evidence | Figures in sampled answers that open a valid source | 100% | Weekly sample | `SHELL` | `SLO-27` |
| `NFR-43` | Honest computation | Results that carry the right label for the kind of computation | 100% | Comparison of label with the run record | `QUANTUM` | `CTL-97` |
| `NFR-44` | Learning | Lessons in use whose promise was reviewed on its date | 100% | Review record | `LEARN` | `CTL-101` |
| `NFR-45` | Network paths | Paths in use with delay, loss and jitter measured each second | 100%; a path without it is *not measured* | Path records; simulated links first | `REGION` | §62.2; `UNK-39` |

The reference computer and phone for speed targets are not chosen yet. Until they are named here with model and year, those targets cannot be reported as met.

These targets come from Part X of the blueprint and apply in the profile where the capability runs. None of them is needed for the smallest useful result.

A figure measured later is recorded with its date, environment, workload and run reference beside the target, never in place of it. If the evidence cannot be produced, the requirement is *unknown*, and work that depends on it is blocked.
