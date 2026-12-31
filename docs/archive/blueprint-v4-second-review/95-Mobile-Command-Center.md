# 95 — Mobile Command Center

How the owner runs the enterprise from a phone. The brief asks: "Design a
centralized mobile-first management application." Related:
[86](86-Autonomy-Authorization.md) authority, [91](91-Observability-SRE.md)
alerts, [94](94-Development-Efficiency.md) commands,
[98](98-Performance-Metrics.md) measures.

## 1. Verdict

- **Extend the portal; no native application, no second interface** (`Q-06`). It
  is already an installable web app with a halt control on every screen and a
  test that it submits no order [V]. Class `IMPROVE`.
- **Five screens: Today, Approvals, Deals, Money, System.** The brief's
  twenty-two dashboards are views inside them, shown only when a record exists.
- **Approvals and the stop first**: `P0`, Phase 2. The rest is `P2`, Phase 15.
- **The stop has a hole.** A restart lifts a halt that a person set, because the
  switch is not restored from the log [V]. It must be a stored row, two taps to
  set and a signature to lift. `REPLACE`, `P0`.
- **A passkey does not show what it signs.** Its prompt names the site; only the
  page shows the act [A]. Section 3.3 is built around that.
- **Do not build** a chat agent that can act, charts that move by the second, or
  notices with content.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| 75 pages: 55 for a trading desk, 11 public, 9 for sign-in and sign-up | `frontend/portal/src/app` | IMPLEMENTED | None names an acquisition, a loan or an owned company, and there is no approvals inbox [V] |
| An installable web app. Offline it shows no figure, and it caches no answer of the platform | `src/app/manifest.ts`, `public/sw.js` | TESTED | `KEEP`, with the decision against a native application in `frontend/mobile/README.md`: "two codebases drift" |
| No control composes an order; any write that is not one of five is refused | `tests/boundary.spec.ts`, `src/lib/api/endpoints.ts` | TESTED | `KEEP` |
| The halt control | `src/components/chrome/KillSwitch.tsx` | TESTED | It demands a typed reason to stop. Its "Clear halt" button cannot work: the server answers 403 to everyone (ADR 0065) |
| How a halt is lifted | `docs/ops/RUNBOOK.md`, section 4.2 | DOCUMENTED, drilled | By restarting the process, "because the switch is not resumed from the log". Nothing records who decided it |
| Approval by a key on the phone; notices to the phone; a content security policy for the portal | — | Absent | Searched for the browser calls and in `next.config.ts` [V] |
| A second console, drawn by the server | `backend/crates/apps/qip-web`, 3,050 lines | TESTED | A library inside `qip-api`. It stays and gets no new page. `CONSOLIDATE` |

## 3. Design

### 3.1 Five screens, twenty-two dashboards

```mermaid
flowchart TB
    PH["Owner's phone"] -->|"sign-in at the provider's door"| PO["Portal: draws, keeps nothing"]
    PO -->|"reads"| HQ["qip-hq: stored views"]
    HQ --> DB[("Records")]
    PO -->|"stop: two taps"| K["Authority kernel"]
    PH -->|"signature over one request"| K
    K --> DB
    K -->|"kind and time"| N["Outside notifier"]
    N -->|"notice"| PH
    HQ -.->|"question and list of views"| M["Model: names a view"]
    PH -.->|"if the page is down"| APP["Provider's own app: machine off"]
```

| Screen | Dashboards of the brief | Read from | Record exists from |
|---|---|---|---|
| Today | EXECUTIVE MANAGEMENT | `obs.kpi_value`, `obs.alert`, `gov.stop_state` | Phase 2 |
| Approvals | APPROVALS | `gov.action_request`, `gov.approval` | 2 |
| Deals | ACQUISITION PIPELINE; BUSINESS VALUATIONS; FINANCING OPPORTUNITIES | `acq.deal`; `acq.valuation`; `acq.structure`, `acq.stress_result` | 3; 4; 5 |
| Deals | INVESTOR AND LENDER RESEARCH | `acq.counterparty`, `acq.provider_match` | 7 |
| Money | FINANCIAL PERFORMANCE; RISK MANAGEMENT | `acct.cost_entry`, `acct.budget`, `acct.period_close`; `risk.limit`, `risk.limit_check` | Costs 1; the rest 10 |
| Money | REVENUE GENERATION | `ops.income_route`, `ops.experiment` | 8 |
| Money | PORTFOLIO MANAGEMENT; INVESTMENT STRATEGIES | `fin.book`, `fin.attribution`; `fin.strategy` | 12 |
| Money | OWNED COMPANIES; BUSINESS TRANSFORMATION; PRIVATE EQUITY FUNDS | `ops.company_report`; `ops.initiative`; `ops.fund_evaluation` | 18; 19; 22 |
| System | INFRASTRUCTURE; SOFTWARE DEVELOPMENT | `obs.environment`, `ops.backup_set`; `eng.build_session`, `eng.release` | 1; 13 |
| System | AI AGENTS; MODEL PERFORMANCE | `ai.agent_run`; `ai.model_call`, `ai.drift_signal` | 1; 14 |
| System | ACCOUNT MANAGEMENT; DATA SOURCES | `id.account`, `id.access_review`; `data.source`, `data.feed_run` | 2; 3 |
| System | SECURITY; COMPLIANCE | `gov.control_check`; `gov.activity_finding` | 2 |

- **Every figure carries its record, its age and its kind of money.** Simulated
  figures stand under the words PAPER TRADING, never in one panel or one sum
  with real ones (`F79`, `BP4-D14`). While prices come from the built-in
  generator, "generated prices" stands there too.
- **One page need not wait for the books.** Once a month the owner types four
  numbers: what is owned, what is owed, what can be reached in a week, and what
  is guaranteed. Money shows them with their date from Phase 2. An owner about
  to sign a guarantee needs that page more than any chart.
- **The trading pages stay in the code.** Those whose program Version A runs
  become views, such as positions, strategies, limits, audit, models and agents.
  Regions, mesh, venues, corridors and wallet leave the phone's menu until their
  program is switched on.
- **Today is the owner's page of v14.0**: "money now, what changed and why, what
  it learned, what worries it, and what it needs" (section 57.4) [V]. Above the
  five, one line says whether the platform runs; below them sit the nine
  measures of [98](98-Performance-Metrics.md). Most days it should say "Nothing
  needs you." The weekly letter, the digest of [91](91-Observability-SRE.md),
  has the same five parts. A model may phrase a sentence in it, never a number.

### 3.2 Two cards

**An opportunity.** Six rows fit one screen, and the seventh opens on a tap.

| Row | Fields of the brief | Read from |
|---|---|---|
| Where it stands | Company; Deal status; Recommended next action | `acq.company`, `acq.deal`, `acq.memo`. "Stop" is an answer |
| The price | Asking price; Estimated fair value | `acq.listing`; `acq.valuation`, always a range |
| Can it be paid for | Financing feasibility; Required equity; Monthly debt service | `acq.structure`, `acq.stress_result` |
| What is left | Estimated operating cash flow; Free cash flow | After debt, tax and a manager's pay ([55](55-Acquisition-Financing.md)) |
| What is wrong | Acquisition risks | `acq.finding`: the three largest, in dollars |
| How sure | Evidence confidence | The weakest source behind the price: stated, documented or verified |
| More | Industry; Location; Listing source; Revenue; EBITDA; Growth opportunities | `acq.company`, `acq.channel`, `acq.financial_fact`, `acq.thesis`. Growth is never in the price ([49](49-Business-Valuation.md)) |

**An owned business**, weekly, from [62](62-Portfolio-Company-Operations.md). A
missing feed reads "unknown", never last week's figure.

| Row | Fields of the brief | Read from |
|---|---|---|
| This week | Cash flow; Bank balances; Debt obligations | `ops.company_report`, `acct.obligation`, `ops.covenant` with the room left |
| This month | Revenue; Profitability; Sales pipeline; Customer retention; Operating performance | `ops.company_report`, after the close |
| People and systems | Employee metrics; Technology health | Counts and hours by role, never a name; `ops.company_connection`, `acq.system_record` |
| Ahead | Improvement initiatives; Growth opportunities; Estimated enterprise value | `ops.initiative`; the yearly range of [68](68-Exit-Strategies.md) |

### 3.3 Reading and signing a request

The page shows, in this order: the most it can cost and whose money; who
receives it, marked NEW or CHANGED where the party or its account is; what
cannot be undone; the challenger's objection, with the split between readers
past the bar (proposed for `Q-113`); the evidence, weakest first; when it
lapses, which is never into yes. Refusing is one tap. Approving is one signature
for one request, valid two minutes ([86](86-Autonomy-Authorization.md)). There
is no "approve all". What makes the page worth trusting:

1. **What is shown is what is hashed.** The browser builds the hash from the
   fields on the screen, and the kernel compares it with its own.
2. **Nothing else runs on it**: no outside package, a content security policy,
   protected files ([89](89-Security-Architecture.md)).
3. **The kernel answers by another road.** After each signature a notice names
   the class of act, sent by the notifier and not by the portal.
4. **Wider authority waits until morning**, and Today shows it (`Q-377`).
5. **The platform has no hands.** In Version A the owner makes each outside act
   and records it, so a wrong signature moves no money.

**At most five requests a week, two in a day** [A] (`Q-166`). The week's plan of
[96](96-Improvement-Scheduler.md) is one of them, and the rest wait by deadline.
The weekly letter counts decisions made in under twenty seconds (`F58`).

### 3.4 Stopping

| Control | Stops | Goes on |
|---|---|---|
| Agent suspension | One role, or all; a running job ends at its next step | Stored views, jobs without a model |
| Spending controls | Paid calls above the fixed costs. Lowering a ceiling is two taps; raising one is a request | Reading, backups |
| Trading suspension | The simulated cycle and any advisory ticket. No live trading exists to suspend | Books, research, deals |
| Emergency shutdown | Everything above L1 | This page, the record, backups, notices |

Two taps and no typing: Stop, then Everything, already chosen. The reason is
asked afterwards and must be there before the release. Every job reads the stop
as a stored row before it works, and no restart lifts it. If the page does not
open, the owner turns the machine off in the provider's own app [A]; the
platform is safe when off ([91](91-Observability-SRE.md)).

### 3.5 Notices, the search bar and later versions

**Notices** hold a kind and a time, nothing else: "Approval waiting, 14:05." A
locked phone shows them to anyone near. There are twelve kinds: the ten alerts of
[91](91-Observability-SRE.md), a waiting request, and the receipt for a
signature. Quiet hours hold all but alert 2 (`Q-366`). One sender, the outside
notifier (`Q-365`), with mail as the second road. Proposed for `Q-146`: retire
the script that texts through a mail gateway.

**The search bar** replaces a box that finds pages and can start a cycle [V].
Three ways to an answer, cheapest first: a command such as `/deals` opens a
stored view; words search names and records; a question goes to a small model,
which picks one view from a closed list. The bar names that view above the
answer. The model sees the question and the list, never the records, and it
starts nothing: "approve the loan" opens the Approvals screen.

**Version B** adds a page for each owned company, and gives the approval page an
address of its own, served by the authority process. **In C** other people sign
in, each to one company and one role. A native application waits for a measured
need (`BP4-D18`).

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ctl.notice-sent.v1` | `svc.ctl.scheduler` | notice id, kind, subject reference, channel, sent at | `svc.obs.audit`, `svc.obs.slo` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ctl/today` | The state of the stop, the five parts, the nine measures | L1 | none in; each figure out with its record and age |
| `GET /v1/ctl/views` | The views that have a record, and how long each was open. That gives most of the owner's hours without a diary (`Q-52`) | L1 | month |
| `POST /v1/ctl/search` | A command, words or a question, answered by a stored view | L1 | text in the body, so no log holds it; view, filters and links out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ctl.notice` | id, kind, subject_ref, channel, sent_at, opened_at | `svc.ctl.scheduler` | internal |
| `ctl.view_use` | view_id, month, opened, minutes, last_opened_at | `svc.ctl.scheduler` | internal |

## 5. Brief coverage

The dashboards are in section 3.1 and the fields of both cards in 3.2. Under
"Support": Executive summaries are the weekly letter (3.1); Approval workflows
are 3.3; Spending controls, Agent suspension, Trading suspension and Emergency
shutdown are 3.4; Mobile notifications, Natural language interaction and
Searchable records are 3.5.

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read, search, ask | L1, in a session of twelve hours at most |
| Engage any stop, lower a ceiling | Any principal, without a signature |
| Decide a request, lift a stop, raise a ceiling, widen a grant | L5, one signature each |
| Change a view; change the approval page, the stop or the label | L3; L5, protected paths |
| Submit an order, move money, send a letter | No control exists, and a test keeps it so |

## 7. Cost and value

Hosting is capped at 2 dollars a month ([87](87-Cloud-Infrastructure.md)). Ten
questions a day cost 0.09 to 1.80 dollars a month by tier [E: `R-25`, 2,000
tokens in, 200 out]. v14.0 allows the owner thirty minutes a week [V]; five
requests of four minutes and a five-minute letter take twenty-five [E]. Stop: a
view unopened for a quarter goes; two weeks over the cap cut request classes.

## 8. Validation

Nothing in section 3 has been built. The portal's browser suites exist and were
not run for this review. To add, at a phone's width:

- `a_restart_does_not_lift_the_stop`
- `the_stop_takes_two_taps_and_no_typing`
- `the_hash_that_is_signed_is_built_from_the_fields_on_the_screen`
- `a_notice_holds_no_name_no_amount_and_no_company`
- `a_view_without_a_record_is_not_in_the_menu`
- `no_simulated_figure_is_drawn_without_the_words_paper_trading`
- `no_control_submits_an_order_moves_money_or_sends_a_letter`

Mutation for the first: leave the stop out of the restore and see it fail. Drill:
everything stops within a minute, from a phone, on mobile data. Exit: a full week
run from a phone ([107](107-Implementation-Roadmap.md)).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A compromised portal shows one act and has another signed | A grant nobody meant | Section 3.3. In Version A the risk is reduced, not removed |
| The phone is lost while unlocked (`F47`) | Deal data is read; nothing can be signed without the owner | End the session at the provider; nothing is stored on the phone |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-376 | Today's five tabs come from section 40.8 of an earlier blueprint, and a test holds their names. Do they give way to these five? | Owner | Phase 15 |
| Q-377 | Do a wider grant, limit or ceiling wait until the next morning before they take effect? The proposal is yes | Owner | Phase 2 |
| Q-378 | May a question that names a deal go to a model vendor? | Owner, with `OD-12` | Phase 15 |
| Q-379 | Does the first revenue experiment need a public page, and is it the existing site or one page of its own? Until then the eleven public pages stay off | Owner | Phase 8 |
