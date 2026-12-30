# 70. Business creation, build against buy

> [Blueprint v4](README.md). Built today: partial: a paper product-resale simulation exists in the kernel. Authority: drafts; anything public waits for Door 1.

## Build, buy, partner, invest, license or reject

| Choice | Wins when | Loses when |
|---|---|---|
| Build | Code and data are most of the value; first customers are reachable | Trust, permits or routes are most of the value |
| Buy | Customers and cash flow already exist at a price debt can carry | The substitute is a weekend of agent work |
| Partner | Someone has the customers, we have the tool | Nobody signs who does what |
| Invest | We want exposure without the work | Control matters |
| License | We own something others need | They could copy it |
| Reject | None of the above clears the hurdle | |

The comparison is made in one unit: expected net cash over five years per dollar at risk and per hour of the owner's time, with a probability of reaching month 12. Building is cheap in dollars and dear in months without income. Buying is the reverse. Software cost has fallen quickly while the cost of winning a customer has not, which moves the boundary toward **build the product, buy the customers**.

## Candidate products, judged

| Opportunity | First view |
|---|---|
| Acquisition screening and seller-financials checker for individual buyers | Strongest. We need it ourselves, buyers exist, lenders now demand verified past earnings (S1) |
| Strategy honesty check | Already in v14.0 §46.3. The statistics exist in the tree |
| Industry-specific AI applications, workflow automation, business process automation | Only from inside an owned company, where the problem is seen daily |
| Subscription intelligence, research services, commercial forecasting, financial analytics | Possible after a public scored record |
| Licensed data products, specialized APIs | Only on data we may resell. Most feeds forbid it |
| AI SaaS products in general, digital products | Crowded; no advantage |
| Software development tools, infrastructure optimization, technology licensing | The guard and evidence tooling in this repository might interest teams running coding agents. Ask ten of them first |

## Package for each opportunity

Business case, market research, customer problem, product requirements, competitive analysis, pricing model, financial projections, technical architecture, prototype, commercial validation plan, go-to-market proposal, operating expense model and break-even analysis. In that order the first document is the customer problem, on one page. The rest is written only after someone outside has asked for it. v14.0 §46.4 already forbids more than two days of building before that.

```mermaid
flowchart LR
  I[Idea] --> P[One-page problem]
  P --> T{Ten conversations<br/>or a deposit?}
  T -->|no| R[Reject, keep the reason]
  T -->|yes| C[Compare build, buy,<br/>partner, invest, license]
  C --> M[Smallest paid version]
  M --> G{Three paying<br/>in 60 days?}
  G -->|no| R
  G -->|yes| S[Its own books and kill rule]
```
