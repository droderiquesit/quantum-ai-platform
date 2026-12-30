# 81. Autonomous testing

> [Blueprint v4](README.md). Built today: large suite, mutation rule, seven required checks. Authority: runs freely; cannot change acceptance rules.

## Tests by kind

| Kind | Guards | Here |
|---|---|---|
| Unit testing | One rule | Plenty |
| Integration testing, API testing, contract testing | Seams; portal against API document | Responses not yet described |
| Browser testing, end-to-end testing | A person's path: listing to verdict to approval | One path per release |
| Regression testing | Old faults | One per defect |
| Property-based testing | Money: splits add up, schedules reach zero, no order of posting changes the total | Add for the deal model |
| Mutation testing | Tests that test nothing | House rule |
| Performance testing, load testing | 200 listings in ten minutes on one host | Small |
| Data validation | Contracts per source | Extend |
| Financial calculation validation, acquisition model validation | Against a second program and hand-worked cases | **First priority** |
| Accounting reconciliation | Books against bank | Daily check |
| AI model evaluation | Task sets of at least 50 real cases | To create |
| Infrastructure testing, recovery testing, resilience testing | Restore, disk full, vendor off | Monthly, yearly |

## The golden deals

Ten invented companies with known answers: a good one, one with false add-backs, one with a customer about to leave, one with cash sales that never reach the bank, one with a licence that dies with the seller, and so on. Every change to the deal desk must give the known verdicts. `deal_model.py` supplies the first arithmetic cases and stays as the independent second program after the Rust version exists.

## Protecting the judge

```mermaid
flowchart LR
  A[Author agent] -->|branch| CI[CI with tests<br/>from the main branch]
  A -. no access .-> H[(Holdout and<br/>golden answers)]
  CI --> E[Evaluation service] --> H
  E -->|pass or fail only| A
  P[Change to a test,<br/>threshold or check] --> O((Owner))
```

- Changes to tests, limits, golden answers or CI are separate from code changes and need the owner.
- The count of tests, skipped tests and assertions is compared with the main branch. A fall blocks the merge until explained.
- Agents cannot weaken acceptance criteria, remove legitimate tests, suppress failures or manipulate evaluation results, because those files are outside what they may merge.

## Honest limits

689,000 lines of tests exist and this review ran the acceptance part. Volume is not proof: none could have shown that nobody uses the product.

## Failure

A flaky test: quarantined by the owner with an end date, never by an agent. Slow suite: tiered, with the full one before every release.
