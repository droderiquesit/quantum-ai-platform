# Contract: as-of questions, lineage, identity, memory and search

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `as_believed` | subject, attribute, instant, purpose | what was known here then, and whether it was later corrected | no instant, no purpose, outside kept history |
| `as_published` | the same | what the source had published then | the same |
| `best_known` | subject, attribute, purpose | the current value and its version | no purpose |
| `training_rows` | definition versions, decision times | values available at each time, or the reason missing | any time supplied for joining |
| `trace` | output | path to the original | an output without lineage |
| `impact` | source or entity | everything derived from it | unknown identifier |
| `merge`, `unmerge` | entities, evidence, person if required | entity and consequences | conflicting identifiers, evidence below the threshold |
| `remember` | kind, statement, source | memory | a model's opinion as the only source |
| `search` | question, asker, company, instant | passages with digests, what was not found, whether degraded | an asker without a company scope |
