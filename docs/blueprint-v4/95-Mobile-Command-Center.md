# 95. Mobile command center

> [Blueprint v4](README.md). Built today: 75-page portal installable on a phone, kill switch on every page; no inbox, no push. Authority: reading; approvals by passkey.

## Four tabs

The brief lists 22 dashboards. On a phone they become four tabs and a search field. The rest is one tap deeper.

| Tab | First screen | Holds these areas |
|---|---|---|
| **Today** | What needs you, at most five items | Approvals, executive management, risk management, compliance |
| **Deals** | Pipeline by stage | Acquisition pipeline, business valuations, financing opportunities, investor and lender research, private equity funds |
| **Money** | What we own, owe, spent | Financial performance, portfolio management, investment strategies (`PAPER TRADING`), owned companies, business transformation, revenue generation |
| **Machine** | Green, or what is wrong | AI agents, model performance, data sources, account management, software development, infrastructure, security |

```mermaid
flowchart TB
  N[Notification] --> T[Today]
  T --> I[Item: worst case first,<br/>claims, objection, amount]
  I --> A[Approve: passkey]
  I --> R[Refuse: reason]
  I --> Q[Ask: question goes back]
  T --> ST[STOP: one tap, everywhere]
```

## Deal card

Company, industry, location, listing source, revenue, EBITDA, free cash flow, asking price, estimated fair value, financing feasibility, required equity, monthly debt service, estimated operating cash flow, growth opportunities, acquisition risks, recommended next action, evidence confidence and deal status. Each figure carries a mark for its label: seller-reported, verified, estimated. Example from [document 55](55-Acquisition-Financing.md):

```
Example Services Co.   Regional trade    STAGE: screened
Ask 2,387,200          We would pay up to 1,579,697
Cover at ask 1.04 (need 1.50)            VERDICT: NO
Cash 400,000 est.   Your cash 267,747   Guarantee 2,409,726
Weakest claim: 60,000 of add-backs, seller only
Next: none, unless price falls 34%
```

## Company card

Revenue, profitability, cash flow, bank balances, debt obligations, customer retention, sales pipeline, employee metrics, operating performance, technology health, improvement initiatives, growth opportunities and estimated enterprise value. The first line is always weeks of cash and cover ratio.

## Functions

| Function | How |
|---|---|
| Natural language interaction | Question turned into a query over claims; answer lists its sources. It cannot approve or change anything |
| Mobile notifications | Five "now" alerts and one morning digest. Text shows no names or amounts on a locked screen |
| Approval workflows | [86](86-Autonomy-Authorization.md) |
| Searchable records | One field across deals, claims, decisions |
| Executive summaries | Weekly page in ten lines |
| Spending controls | Caps can be lowered at once, raised after a day |
| Agent suspension | Per role |
| Trading suspension, emergency shutdown | Existing kill switch |

## Path

Keep the web app; no store app. Hide every page without real data behind a "laboratory" switch, build the inbox and the deal card, then ask what is still missed. Works offline for reading the last state, with its time shown.

## Failure

Notification not delivered: the outside check sends by a second channel. A screen that shows old figures as current is the worst fault; every number therefore shows its age when over a day.
