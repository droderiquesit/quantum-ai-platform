# 54. Legal and regulatory due diligence

> [Blueprint v4](README.md). Built today: nothing. Authority: a lawyer decides; the platform prepares.

## Role of the platform

It collects, indexes and compares. It does not give legal advice, and no clause reading of its own is final. The saving is in the lawyer's hours: counsel receives an indexed file with quoted clauses, not a folder of scans.

## Checklist

| Area | Collected | Question for counsel |
|---|---|---|
| Corporate ownership | Formation documents, ownership ledger, state status, liens search | Can the seller sell all of it, free of claims? |
| Contracts | All above 1% of revenue or cost | Which are at risk? |
| Change-of-control provisions | Quoted clause and page for each contract | Whose consent is needed before closing? |
| Litigation | Court search by entity and owner, demand letters | Exposure, insurance cover |
| Regulatory obligations, licensing | Permit list with holders and expiry | Which cannot transfer, and how long does a new one take? |
| Employment obligations | Classification of contractors, wage claims, non-competes | Back-pay exposure |
| Intellectual property | Registrations and assignments ([document 53](53-Technology-Due-Diligence.md)) | Clean chain of title? |
| Environmental obligations | Site history where property or chemicals are involved | Is a site assessment needed? |
| Data protection requirements | What personal data, where, under which promises | Does the sale itself need notice or consent? |

## Asset purchase or stock purchase

| | Asset purchase | Stock purchase |
|---|---|---|
| Old liabilities | Mostly stay with the seller, with exceptions such as some taxes and employment claims | Come with the company |
| Contracts and licences | Must be assigned one by one | Usually stay, subject to change-of-control clauses |
| Tax | The buyer usually gets a stepped-up basis | Usually not, without an election |
| Speed | Slower paperwork | Faster |

Small purchases usually start as asset deals for the first reason. The choice changes the after-tax price for both sides, so the model shows both, and a tax adviser confirms.

## Items the brief omits

- **Seller non-compete**, with enforceability checked in the state.
- **Successor tax liability.** Many states issue a clearance certificate. Ask for it.
- **Merger notification.** Large deals need a federal filing before closing. The threshold is adjusted each year, so it is looked up for the deal. Small first purchases are far below it.
- **Franchise and landlord consent**, which can hold the whole deal.
- **Broker and finder rules.** A federal exemption covers brokers of small private companies and does not cover raising capital ([document 112](112-Research-References.md), S7). A person paid a success fee for finding investors may need a licence. The platform flags any such fee.

## Process

```mermaid
flowchart LR
  DOCS[Data room] --> IDX[Index and quote clauses]
  IDX --> DIFF[Compare with seller's statements]
  DIFF --> Q[Question list]
  Q --> LAW[Counsel reviews]
  LAW --> F{Finding}
  F -->|fixable| CP[Closing condition,<br/>price or indemnity]
  F -->|not fixable| STOP[Stop]
```

## Measure

Counsel marks each extracted clause right or wrong. Below 98% correct on change-of-control clauses, extraction is switched off for that clause type and a person reads them all.
