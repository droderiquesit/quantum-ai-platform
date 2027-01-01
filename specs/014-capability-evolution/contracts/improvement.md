# Contract: register, classify, promote, return, retire

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `register_candidate` | contents, lineage | `candidate_id`, class | contents without a digest |
| `classify` | the change | class and the reason | nothing; unknown means a person decides |
| `promote` | candidate, judgment | next stage | no judgment, other contents, judge in lineage, skipped step, rule not met |
| `observe` | readings of a canary | keep or return, with the trigger | missing readings count as a trigger |
| `review_capability` | use and contribution | state proposed | active without a user |
| `submit_item` | measure, threshold, alternatives | item | parts missing; a fourth attempt |
