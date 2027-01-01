# Contract: register, grant, exchange

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `register_brain` | contract | `brain_id`, version | a missing attribute, a second leader |
| `issue_envelope` | region, grant, loss budget | signed envelope | a sum above the limit |
| `current_limits` | envelope, age | limits | an old sequence, a bad signature |
| `publish_belief` | belief | receipt | no end, no author, no evidence |
| `rejoin` | region, positions | differences, then a new envelope | open differences |
