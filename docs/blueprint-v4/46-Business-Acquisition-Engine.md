# 46. Business acquisition engine

> [Blueprint v4](README.md). Built today: nothing. Authority: research and drafting only.

## What it answers

The brief lists seventeen questions. Each has one place where it is answered, by one method, and an honest limit.

| Question | Answered by | Limit |
|---|---|---|
| What companies are available for acquisition? | Discovery, [document 48](48-Business-Discovery.md) | Only sources whose terms allow it |
| Why are they being sold? | Seller claim, checked against owner age, trends and filings | The true reason is often learned late |
| Are they actually profitable? | Quality of earnings, [document 50](50-Financial-Due-Diligence.md) | Needs the seller's records |
| Is the asking price justified? | Valuation range against the asking price, [document 49](49-Business-Valuation.md) | Private comparables are thin |
| Can the business support acquisition debt? | Cover ratio, base and stressed, [document 55](55-Acquisition-Financing.md) | Only as good as the verified earnings |
| How much buyer capital would be necessary? | Sources and uses | Lender decides in the end |
| What financing structures are available? | Structure comparison, document 55 | Rules change; each carries a checked date |
| Which investors or lenders might be suitable? | [Documents 56](56-Lender-Discovery.md) and [57](57-Investor-Discovery.md) | A match is a guess until they answer |
| Can the platform improve the business? | Improvement register, [document 60](60-Business-Transformation.md) | Never counted in the price |
| Can operations be automated? | Process inventory in diligence | Seen from outside, this is an estimate |
| Can revenue be increased? Can expenses be reduced? | Initiatives with cost, benefit, confidence | Revenue gains are discounted hardest |
| Can the company operate without the original owner? | Owner-dependency test, [document 52](52-Operational-Due-Diligence.md) | The commonest hidden defect |
| Can the business scale? | Margin on the next unit of revenue, bottleneck list | |
| What could cause the acquisition to fail? | Failure list, [document 97](97-Failure-Scenarios.md), plus the challenger's memo | |
| What is the potential exit value? | [Document 68](68-Exit-Strategies.md), at the purchase multiple or lower | Never assume a higher multiple |
| Is building a competing company more economical? | Build, buy, partner comparison, [document 70](70-Business-Creation.md) | |

## Deal types

| Type | Position |
|---|---|
| Entire business acquisitions, majority ownership, asset acquisitions, stock acquisitions | Supported first |
| Management buyouts, corporate carve-outs, add-on acquisitions | Supported by the same model once one deal has closed |
| Intellectual property acquisitions, acqui-hires | Supported as small asset purchases |
| Minority ownership, strategic investments, joint ventures, strategic partnerships, business combinations | Modelled on request. A minority stake without control is worth less than its share, and the model applies a stated discount |
| Search fund investments, private equity fund investments, co-investments, secondary investments, direct private investments | [Document 66](66-Private-Equity-Fund-Investing.md) |
| Leveraged buyouts | Same arithmetic, stricter debt limits (document 55) |
| Distressed acquisitions | Deferred. Bankruptcy sales need counsel and speed the owner does not have at first |
| Roll-up strategies | Deferred until one company has run well for a year ([document 65](65-Roll-Up-Strategies.md)) |

International targets are screened for information and not pursued at first: lending, licensing and enforcement all get harder across a border.

## The deal record

```mermaid
stateDiagram-v2
  [*] --> Found
  Found --> Screened: criteria applied
  Screened --> Rejected: knock-out rule
  Screened --> Valued: passes
  Valued --> Rejected: price above maximum
  Valued --> OwnerInterest: owner says pursue
  OwnerInterest --> UnderNDA: owner signs
  UnderNDA --> Indicative: verified enough to offer
  Indicative --> LOI: owner and lawyer sign
  LOI --> Diligence
  Diligence --> Rejected: deal breaker
  Diligence --> Financed: lender commits
  Financed --> Closed: owner signs
  Closed --> Operating
  Rejected --> [*]
```

Every transition to the right of `Valued` needs a recorded owner act. The state machine has no path that skips one, which is the same structural approach the paper-trading boundary uses.

## Cost discipline

Screening costs cents. Diligence costs tens of thousands of dollars. The engine therefore spends in steps: it states the cost of the next step and the single question that step settles, and stops if the answer would not change the decision ([document 22](22-Value-of-Information.md)). The [funnel in document 47](47-Deal-Origination.md) carries the numbers.

## Done when

Each question in the first table returns an answer with its evidence label for a real listing, and the state machine refuses, in a test, every transition that lacks its owner act.
