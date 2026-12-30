# 6. Business capabilities

> [Blueprint v4](README.md). Built today: see the map. Authority: per capability.

## Capability map

Depth 0 is absent, 1 designed, 2 built and unused, 3 used weekly, 4 proven to pay.

| Capability | Today | Target in 12 months | Kind | Detail |
|---|---:|---:|---|---|
| Know what the platform and owner own and owe | 1 | 3 | Must | [44](44-Financial-Accounting.md) |
| Find companies for sale | 0 | 3 | Core | [47](47-Deal-Origination.md) |
| Reject bad ones quickly | 0 | 3 | Core | [48](48-Business-Discovery.md) |
| Check seller claims | 0 | 3 | Core | [50](50-Financial-Due-Diligence.md) |
| Price and finance | 0 | 3 | Core | [49](49-Business-Valuation.md), [55](55-Acquisition-Financing.md) |
| Improve and run a company | 0 | 1 | Core later | [60](60-Business-Transformation.md) |
| Sell a product | 0 | 4 | Core | [71](71-Revenue-Generation.md) |
| Forecast and be scored | 2 | 3 | Support | [32](32-Continuous-Learning.md) |
| Test trading ideas | 2 | 3 | Option | [37](37-Strategy-Factory.md) |
| Allocate capital across uses | 1 | 2 | Support | [72](72-Enterprise-Capital-Allocation.md) |
| Control risk | 2 | 3 | Must | [42](42-Financial-Risk.md) |
| Build software safely | 3 | 3 | Must | [84](84-Autonomous-SDLC.md) |
| Run cheaply and recover | 1 | 3 | Must | [92](92-Disaster-Recovery.md) |

Only one capability is used weekly today, and it is the one that builds the rest.

## The organisations named in the brief, reduced

The brief lists 22 kinds of organisation to be at once. As separate units they would compete for one person's attention. Grouped by what they share, four remain:

| Unit | Covers |
|---|---|
| Deal desk | Private equity research organization, business acquisition platform, mergers and acquisitions organization, corporate development organization, capital sourcing organization, venture capital research organization |
| Research | Global intelligence organization, scientific research organization, quantitative research firm, investment research organization, quantum computing research laboratory, data intelligence provider |
| Products | Artificial intelligence company, technology company, software engineering organization, digital product development company |
| Holding | Wealth management platform, investment holding company management platform, portfolio company operating platform, business transformation organization, financial management organization, enterprise risk management organization, autonomous operations center |

## How the units pay for each other

```mermaid
flowchart LR
  PR[Products<br/>small steady cash] --> DD[Deal desk<br/>search costs]
  DD --> HO[Holding<br/>company cash flow]
  HO --> PR
  RE[Research<br/>fewer mistakes] --> DD
  HO --> RE
```

## Order of investment

Must-haves first, then core, then options. An option gets at most one day in ten until a core capability reaches depth 4. By that rule trading and quantum work stop growing now, which is the largest change this review asks for.
