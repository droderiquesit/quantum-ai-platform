# Contract: halt state

Serves `IF-43`. Provider: `qip-authorityd`. Consumers: every program; the effect side by direct read.

| Operation | Caller | Input | Result | Refusals |
|---|---|---|---|---|
| `engage` | Any authorized person; any registered trigger | Level, cause, technical or not | Current level and sequence | None for a valid level. It never lowers, and is never rate-limited |
| `release` | A person, through the console | Target level, approval | New level and sequence | `software_identity`, `approval_missing`, `successor_limited`, `successor_too_early`, `review_missing`, `must_lower` |
| `read` | Any program | — | Level, sequence, since, age | Failure means `H2` |
| `acknowledge` | Each program | Sequence, what was stopped | Recorded | `unknown_sequence` |

**Reader rules**: a cached level may be used for 30 seconds, and by the effect side for none. A sequence lower than one already seen means `H2`.

**Announcement** `au.halt.v1`: level, sequence, since, cause class. It is a hint to read, not the authority.

**What still runs** at each level is the table in blueprint §3.10. A program states at start-up which of its activities each level stops; one without that statement does not start.
