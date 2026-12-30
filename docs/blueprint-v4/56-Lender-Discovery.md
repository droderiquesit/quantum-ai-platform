# 56. Lender discovery

> [Blueprint v4](README.md). Built today: nothing. Authority: research and drafts; the owner applies.

## What helps

Two public facts are worth more than any matching model: which lenders really make acquisition loans in this industry and state, and how those loans turned out. The SBA publishes loan-level data for both. The first build is a table from that file.

## Registry

Held for each provider, lender or investor: organization, public contact information, investment focus, geographic restrictions, industry preferences, transaction size, minimum financial requirements, typical financing structure, participation requirements, published lending criteria, ownership preferences, relevant historical transactions, source references and last verification date. An entry not verified for 180 days cannot appear in a shortlist.

| Type | Found through | Fits |
|---|---|---|
| Commercial banks, community banks | SBA loan data, regulator call reports | Purchases up to $5 million, local borrowers |
| SBA lenders | SBA loan data by industry code and year | First purchase |
| Private credit funds | Adviser registrations, public loan funds' holdings | EBITDA above about $2 million |

## Matching

A rule-based filter first: size, state, industry, structure, citizenship. Then a ranking by the share of that lender's past loans that look like this one and by how few of them were charged off. No model is needed. The output is five names with reasons and one reason each might say no.

Third-party readings of the SBA file put charge-offs on ownership-change loans from fiscal 2018 and 2019 near 5%, below the average for all 7(a) loans, with a median of about 50 months from approval to charge-off (S15). A low figure on a young loan therefore proves little.

## Drafts it prepares

Lender presentations, executive summaries, sources and uses schedules, financial projections, debt repayment models, business improvement plans and risk assessments. Every number links to its claim. Projections are marked as projections, and the lender version shows the stress table without being asked. A lender who finds the weak point alone trusts nothing else in the file.

```mermaid
sequenceDiagram
  participant D as Deal desk
  participant O as Owner
  participant P as Professional
  participant L as Lender
  D->>O: shortlist and draft package
  O->>P: review
  P-->>O: corrections
  O->>L: owner sends, in own name
  L-->>O: questions, terms
  O->>D: terms entered
  D->>O: rerun of every scenario with real terms
```

The platform does not submit applications. It has no credential for any lender portal, and none is planned: a loan application is a sworn statement about a person.

## Independent check

A commercial lender would challenge a 90% loan with thin reserves, a buyer without industry experience, and add-backs without paper. Each has a field in the package, so the owner sees the objection first.
