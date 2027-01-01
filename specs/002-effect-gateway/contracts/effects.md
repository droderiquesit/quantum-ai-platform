# Contract: perform and query an effect

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Call | Input | Output | Refuses |
|---|---|---|---|
| `perform` | warrant, exact parameters, idempotency key | effect with its receipt | with the name of the failed check; nothing has been called |
| `get_effect` | `effect_id` or `warrant_id` | effect and all its receipts | unknown identifier |
| `record_manual` | warrant, evidence reference, person's assertion | effect with a receipt | evidence that does not match the warrant |
| `resolve_unknown` | `effect_id`, outcome, evidence, owner's assertion | added receipt | an effect that is not unknown |

Repeating `perform` with the same key returns the first answer. The same key with other parameters is refused.

Adapter port: `execute(parameters, provider_key)` and `lookup(provider_key)`. An adapter receives only its own credential and cannot read a warrant.
