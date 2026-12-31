# 14. Global data intelligence

> [Blueprint v4](README.md). Built today: 8 catalogued sources, 1 real by default; 7 connectors. Authority: read only; licence gate decides.

## Position

"Everything, everywhere" is the wrong target. **A source is added when a named decision needs it.** Today two decisions matter: *is this company worth a call?* and *can it carry its debt?* The first ten sources serve those. The rest of this document is a map to use when a new decision appears.

Licences and terms below are starting beliefs from general knowledge unless a source code is given. Each source must pass the existing licence gate before use.

## First ten

| # | Source | Decision served | Method | Cost |
|---:|---|---|---|---|
| 1 | Listing alerts from marketplaces and brokers | What is for sale | Alerts sent to the owner's mailbox | Free |
| 2 | Broker packages under a confidentiality agreement | What is claimed | Owner uploads files | Free |
| 3 | SBA loan-level data | Which lenders, what failed | Published files | Free |
| 4 | State business registries | Is it real, how old, liens | Lookup by hand or official interface | Free to small fees |
| 5 | Census business patterns | How many rivals, how many firms | Published files | Free |
| 6 | Federal Reserve rates | Cost of debt | Published series | Free |
| 7 | Bureau of Labor Statistics wages | What a manager costs | Published series | Free |
| 8 | SEC EDGAR | Public peers, buyers of small firms | Official interface, 10 requests a second (S20) | Free |
| 9 | Court and tax-lien records | Hidden trouble | Lookup per deal | Small fees |
| 10 | Seller's bank and tax records | Truth | Owner uploads; IRS transcript with the seller's consent | Free |

## The wider map

| Group | Covers | Likely first source | Priority |
|---|---|---|---:|
| Listed markets | Global equities, ETFs, mutual funds, options, futures, corporate actions | End-of-day vendor or broker feed; redistribution barred | 3 |
| Debt and rates | Fixed income, government bonds, corporate debt, interest rates, yield curves | US Treasury and Federal Reserve data | 2 |
| Other assets | Commodities, foreign exchange, digital assets, real estate, private markets, alternative investments | Frankfurter for currencies (built); official energy and farm prices | 4 |
| Company reports | Earnings reports, regulatory filings, financial statements, institutional holdings | EDGAR | 3 |
| Companies for sale | Business brokerage listings, online acquisition marketplaces, investment banking opportunities, corporate divestitures, franchise opportunities, commercial real estate, intellectual property for sale | Email alerts; broker relations | 1 |
| Owners and succession | Business succession opportunities, retiring business owners | Registry age of firm, licence dates, local talks. No personal profiling | 2 |
| Trouble | Bankruptcy and restructuring announcements, distressed assets | Court notices | 3 |
| Kinds of target | Software companies for sale, digital businesses for sale, manufacturing companies, professional services companies | Same alerts, filtered | 1 |
| Money | Private equity opportunities, venture capital opportunities, commercial lending programs | Adviser filings, SBA | 3 |
| Prices and jobs | Inflation, employment, consumer spending, GDP, industrial production, manufacturing, housing, credit conditions | Official statistics | 2 |
| Policy | Central bank announcements, government spending, monetary policy, international trade, currency movements, economic forecasts | Central banks, customs data | 3 |
| World events | International news, geopolitical developments, elections, regulatory developments, public policy | Official registers first, news later | 3 |
| Physical world | Weather, climate, energy, agriculture, supply chains, shipping activity, demographics, transportation, commodity availability | National Weather Service (built), energy and farm agencies | 4 |
| Science | Scientific research, academic publications, patent publications, quantum research, AI developments | arXiv, OpenAlex, patent office | 2 |
| Technology | Open-source projects, software releases, hardware advancements, semiconductor developments, technology adoption, startup activity, venture capital activity, hiring trends | GitHub releases, advisories | 2 |
| Buyers and products | Consumer sentiment, product reviews, public social trends, search trends, e-commerce trends, product pricing, customer demand, product launches | Per question only; terms often forbid storage | 3 |
| Firms and industries | Business formation, business closures, corporate acquisitions, industry developments | Census formation data, trade bodies | 2 |

## Useful sources the brief does not name

| Source | Why it is valuable |
|---|---|
| Contractor and trade licence boards | Names, ages and complaints for whole industries |
| Building permits by county | Direct demand for trades, monthly |
| Government contract awards | Shows a firm's public customers and amounts |
| Uniform Commercial Code filings | Who lends to whom, against what |
| Workplace safety and environment enforcement records | Hidden liabilities |
| Franchise disclosure documents | Real unit economics and failure rates |
| Job adverts by a target | Turnover and unfilled roles |
| Closed SBA loans by trade code | Base rates of failure by industry |
| The owner's own closed deals and phone calls | Nobody else has them |

## Languages and coverage

Text is stored in its original language, with the translation as a separate derived claim. Figures are always read from the original. Worldwide coverage is a property of the design, since a source is only a connector and a licence record. It is not a goal for the first year, because the owner can finance and run a company only near home.

```mermaid
flowchart LR
  D[Decision needs a fact] --> V{Worth it?<br/>doc 22}
  V -->|no| S[Say unknown]
  V -->|yes| L{Licence allows it?}
  L -->|no| ALT[Other source]
  L -->|yes| C[Connector] --> CL[(Claims with four times)]
  CL --> M{Used in 90 days?}
  M -->|no| R[Retire]
```
