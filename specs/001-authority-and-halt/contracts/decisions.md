# Contract: proposals, limits, approvals and warrants

Serves `IF-39`, `IF-40`, `IF-41`, `IF-42`, `IF-44` and `IF-03`. Provider: `qip-authorityd`. Consumers: any proposer, `ALG-EFFECT`, the approval console. The contract tests belong to the provider; `ALG-EFFECT` keeps one consumer test for warrants.

Version 1. Adding an optional field is compatible. A new effect type, rule condition or answer is a new version, because an old reader must refuse what it does not know.

| Command | Caller | Input | Result | Refusals |
|---|---|---|---|---|
| `submit` | Any identity | Proposal, idempotency key | Policy and risk decisions, reservation if allowed | `incomplete`, `unknown_type`, `unset_parameter`, `stale_input`, `limit_breached`, `halted` |
| `what_if` | Any reader | Proposal | The same, with nothing reserved | As above |
| `reserve`, `settle`, `release` | Metered callers, own lines only | Budget, amount, key | Reservation state | `no_headroom`, `expired`, `not_owner` |
| `challenge` | Console | Proposal digest | One-time challenge bound to digest and purpose | `not_approvable`, `challenge_unread`, `too_early` |
| `approve`, `refuse` | Console, a person | Assertion, decision | Approval, then warrant or *waiting until* | `assertion_invalid`, `digest_changed`, `own_proposal`, `second_person_needed`, `replayed` |
| `revoke` | Owner, risk steward, or the belief service after a retraction (it can only revoke) | Warrant or envelope | New state | `already_consumed` |
| `limits` | Any reader | Scope | Values in force, waiting changes, age | — |
| `change_limit` | Steward or owner | New value, reason | In force, or waiting until | `loosening_needs_owner`, `second_confirmation_missing` |

Every refusal carries `reason`, `rule`, `inputs` and `what_would_change_it`. Errors of the service itself are a separate class, and a caller treats them as a refusal.

**Warrant**: the schema in blueprint §45.6, unchanged. Consumption is `consume(warrant, parameters_digest, effect_id)`, called only by the effect gateway and in the transaction that writes the effect record.

**Example, synthetic**: submitting a $400,000 exposure when $1,100,000 of a $1,240,000 cap is used or reserved returns

```json
{"answer":"deny","rule":"RL-05@1","inputs":{"reserved_minor":"110000000","requested_minor":"40000000","cap_minor":"124000000"},"what_would_change_it":"headroom of 26000000 minor units"}
```
