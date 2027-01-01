# Contract: build, load, run

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `instrument_at` | identifier, date | terms | a date without terms |
| `build_pack` | artifact, data, target | candidate with range and time | no unseen data, no time |
| `load_pack` | signed pack | ready | wrong signature, past end, unknown parent |
| `run` | pack, features | intent or nothing with a reason | input outside range, silent book |
| `quote` | pack, book, stock, calendar | two prices or none | stock limit, toxicity, near an announcement |
