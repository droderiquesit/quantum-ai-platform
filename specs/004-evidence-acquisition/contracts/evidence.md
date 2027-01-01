# Contract: register, fetch, check, convert, delete

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `permitted` | sources, purpose | yes, or the prohibiting record | unread, lapsed, unknown purpose |
| `fetch` | `source_id`, item | raw object | no active record, over a limit, redirect to an unregistered host |
| `check` | raw digest | clean, or quarantined with reasons | nothing; an unavailable check leaves it quarantined |
| `convert` | raw digest, mapping version | canonical events and unmapped fields | an input that is not clean |
| `propose_source` | gap, source, terms | proposal | a source already registered |
| `delete_source` | `source_id`, legal basis | certificate | material under hold, which it lists |

Pushed messages carry the sender's signature, identifier and time. Invalid, old or repeated ones are refused before storage.
