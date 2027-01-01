# Contract: workflows, outbox, accounts, layout tests

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `register_definition` | definition | version | any of the required parts missing |
| `start`, `resume`, `signal` | definition, key | `run_id` | nothing twice for the same key |
| `record_with_message` | state change, message | both or neither | an unknown form |
| `replay` | dead letter | outcome | a message without an owner |
| `register_account` | account | reference | a secret in any field; no recovery way |
| `census` | bills, lists of identities and secrets | unmatched items | nothing; unmatched items are findings |
| `check_layout` | planned layout | refusals by rule | each planted mistake |
