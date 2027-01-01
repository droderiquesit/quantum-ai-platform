# Contract: register, test, judge, trade on paper, record a fund

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `register_strategy` | hypothesis, universe, costs, mark | `strategy_id`, lock | any part missing |
| `run_test` | `strategy_id`, data versions | result; the trial is counted first | no registration, a leak, a universe without failures |
| `judge` | `strategy_id` | verdict, as a claim | a trial count given by the caller |
| `paper_order` | target, prices | fill marked paper | no price, a frozen book, a real venue |
| `record_flow` | fund, kind, amount, date | version, reserve | a commitment without mandate or over the limit |
| `fund_measures` | fund | cash and estimated values apart | nothing; missing values are shown as missing |
