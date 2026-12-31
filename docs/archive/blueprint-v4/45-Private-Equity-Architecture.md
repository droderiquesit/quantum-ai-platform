# 45. Private equity architecture

> [Blueprint v4](README.md). Built today: nothing. Authority: research and drafting only.

## What this is

The part of the platform that finds, values, finances and helps run whole companies. The brief calls it a primary capability. The review agrees, with one correction: **it is a decision tool for one human buyer, and it stays that way.** A lender, a seller and a court all deal with a named person. No amount of software changes who signs.

## Why it ranks above trading

| Question | Public-market trading | Buying one small company |
|---|---|---|
| Where the edge comes from | Beating other forecasters. Public tests of AI traders mostly lost (v14.0 §48.1) | Checking facts others skip, and running the business better |
| What software adds | One input among thousands of competitors | Reading 500 listings and 2,000 pages of records for the cost of one analyst day |
| How many good decisions are needed | Hundreds | One every year or two |
| What a mistake costs | A position | The equity, a personal guarantee and years of work |

The last row sets the design. Volume of deals is not a goal. One bad purchase can erase everything else the platform earns, so the engine is built mainly to say no.

## Shape

```mermaid
flowchart LR
  SRC[Permitted sources] --> FIND[Discovery<br/>doc 48]
  FIND --> SCREEN[Screen<br/>doc 47]
  SCREEN --> VALUE[Valuation<br/>doc 49]
  VALUE --> FIN[Financing model<br/>doc 55]
  FIN --> DD[Due diligence<br/>docs 50 to 54]
  DD --> STRUCT[Structure and terms<br/>doc 58]
  STRUCT --> OWNER{Owner signs<br/>or walks away}
  OWNER -->|close| OPS[Operate and improve<br/>docs 60 to 63]
  OPS --> EXIT[Hold, sell, recycle<br/>docs 68 and 69]
  RISK[Independent risk rules<br/>doc 42] -. veto .-> FIN
  RISK -. veto .-> STRUCT
  CHAL[Challenge function<br/>doc 85] -. objections .-> VALUE
  CHAL -. objections .-> DD
```

## One service, not twelve

All of it is one new service crate, working name `qip-dealdesk`, called from the existing API and command line. Its core is arithmetic and state: no model, no network, exact `Decimal` money. Language models sit outside it in two places only: reading documents into cited claims, and drafting text for the owner. Seventeen agents were asked for in this area; [document 27](27-Agent-Organization.md) reduces them to two.

| Module in the crate | Job | Document |
|---|---|---|
| `listing` | Normalised listing, duplicate detection, source and licence reference | 48 |
| `screen` | Criteria, knock-out rules, reasons | 47 |
| `value` | Methods, scenarios, maximum price | 49 |
| `finance` | Sources and uses, debt service, stress | 55 |
| `diligence` | Checklist, claims, contradictions, missing items | 50 to 54 |
| `deal` | State machine, approvals, expiry dates | 58 |
| `improve` | Initiative register, benefits measured against baseline | 60 |

## Rules that hold everywhere

1. Every number carries one of four labels: seller-reported, independently verified, estimated, or platform assumption. A total takes the weakest label of its parts.
2. No price rests on an improvement that has not happened yet.
3. The screen, the valuation and the financing model run without a language model.
4. The engine never contacts anyone. It prepares drafts ([document 86](86-Autonomy-Authorization.md)).
5. A deal that has not moved for 60 days is closed with its reason. The reason is kept ([document 26](26-Institutional-Memory.md)).

## Failure modes

The engine fails in three ways that matter: it believes a false set of books (controls in [document 50](50-Financial-Due-Diligence.md)), it approves too much debt ([document 55](55-Acquisition-Financing.md)), or it finds nothing worth buying and the owner lowers the bar out of impatience. The third is the most likely. The control is that criteria are written before the search starts, and loosening one is recorded with a reason and shown on the deal afterwards.

## Done when

- Fifty real listings were screened and the owner agrees with at least 45 of the verdicts.
- Ten closed transactions with known outcomes were valued blind, and the actual price fell inside the stated range at the stated rate.
- One seller's records went through full diligence with every number traced to a page.
