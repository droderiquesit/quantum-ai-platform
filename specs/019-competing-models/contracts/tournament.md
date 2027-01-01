# Contract: open, seal, settle, weigh

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `open_round` | question, rule, deadline | `round_id` | no settlement rule |
| `seal` | round, rival, digest | receipt | after the first reveal |
| `reveal` | round | all answers together | answers still missing before the deadline |
| `settle` | round, outcome, evidence | scores | no evidence |
| `combined` | round | distribution, spread, objection, weights | nothing; a single answer is marked as one |
