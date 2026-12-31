# 58. Transaction structuring

> [Blueprint v4](README.md). Built today: nothing. Authority: modelling only; no autonomous signature.

## Choosing the form

| Structure | Use when | Watch for |
|---|---|---|
| Asset purchases | Default for a small first deal | Contracts and licences must transfer |
| Equity purchases | Licences or contracts cannot move | Old liabilities come along |
| Mergers | Combining two owned companies | Tax form, dissent rights |
| Partial acquisitions, staged acquisitions | Seller wants to leave slowly | Price for the second stage fixed now; lender rules |
| Majority recapitalizations | Seller keeps a share | Governance agreement |
| Management buyouts | Team can run it | Their capital is small |
| Leveraged buyouts | Stable cash, real assets | The five rejection rules in [document 55](55-Acquisition-Financing.md) |
| Seller-financed arrangements | Bank says no for a fixable reason | The seller becomes your lender with full knowledge |
| Earnouts | Honest disagreement about next year | Define the measure and who controls it |
| Rollover equity | Seller's relationships matter | Exit rights |
| Joint ventures | Testing a combination | Usually ends in a purchase or a quarrel |

## Terms that move value

| Term | Model input | Default |
|---|---|---|
| Purchase price adjustments | Dollar for dollar against closing accounts | On |
| Working capital adjustments | 24-month average as the target | On. Leaving it out is the commonest way to overpay |
| Escrow arrangements | Share of price, months | 10%, 12 to 18 months, to be negotiated |
| Indemnification requirements | Cap, basket, survival | Counsel |
| Seller transition periods | Weeks full time, then on call. SBA rules limit how long and in what role | 90 days full time |
| Management retention | Payments at 6 and 12 months | Named people from [document 52](52-Operational-Due-Diligence.md) |
| Financing contingencies | Right to leave if the loan fails | On |
| Closing conditions | Consents, licences, key customer call done | Listed one by one |
| Post-closing obligations | Non-compete, records access, tax cooperation | On |

Each risk found in diligence goes to exactly one place: a lower price, an escrow, a condition, or a reason to stop. A risk assigned nowhere is reported as open.

## Matching risk to term

```mermaid
flowchart LR
  F[Finding] --> Q{Can it be measured?}
  Q -->|yes, certain| P[Price]
  Q -->|yes, uncertain| E[Escrow or earnout]
  Q -->|fixable before closing| C[Condition]
  Q -->|no| S[Stop, or insure]
```

## Purchase price allocation

An asset deal needs an agreed split of the price between equipment, customer lists, goodwill and a non-compete. The split changes tax for both sides in opposite directions, so it is part of the negotiation, not paperwork afterwards. A tax adviser signs it off.

## Limits

No autonomous execution of legally binding agreements. The platform holds no signing credential and no e-signature account. A letter of intent is mostly non-binding, but its exclusivity and confidentiality clauses usually bind, so it is a level 5 act like the rest ([document 86](86-Autonomy-Authorization.md)).
