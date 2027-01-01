# Contract: start, prove, fund, check, compare

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `start` | problem, buyer, rules | `venture_id`, digest of the rules | rules without thresholds or dates |
| `add_evidence` | kind, payment reference | rank | a payment rank without a payment |
| `advance` | stage | new stage | missing evidence, by name |
| `request_tranche` | purpose, caps, expiry | proposal | no rules; cash plan below the approved amount |
| `check` | date, records | continue or stop, with the rule | nothing; a failed check stops releases |
| `compare_routes` | need | six routes with net value | no passed demand test |
