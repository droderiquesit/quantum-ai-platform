# Contract: notice, ticket, ask, judge

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `notice` | reading, evidence | item or the earlier item | no evidence |
| `write_ticket` | item | ticket on hold | an empty field; private text in the public part |
| `may_act` | act, item, mandate | yes, or a question for the owner | no mandate, halt, cap, loss limit, owner-only act |
| `start_round` | item, cap, date, number | round | a second change; above the ceiling |
| `close_round` | round, result, verdict | next step | a verdict from the builder or its family |
| `record_change` | kind, outcome | clean run or question | the engine setting *automatic*; a protected part |
