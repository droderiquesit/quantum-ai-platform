# Contract: calculate, call a model, ask, research, use a tool

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `calculate` | function, inputs with units | calculation record | missing, non-finite or wrong unit; two results that disagree |
| `call` | task, labels, reservation, answer form | answer, call record | label, secret, budget, unlisted version, all routes down |
| `submit_question` | text, `serves`, origin | state and reason | nothing; an unjustified one is rejected and kept |
| `run` | `question_id`, limits | brief, complete or not | no reserved budget |
| `use_tool` | token, tool, arguments | result marked as data | outside the token, expired, outside effect |
