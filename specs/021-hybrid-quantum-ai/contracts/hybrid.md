# Contract: submit, run, judge

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `submit_problem` | problem | digest | no budget, deadline or baseline |
| `run_methods` | digest, methods | results; the classical one always | hardware without access; over budget |
| `judge` | results, rule | verdict proposal | a rule written after the runs |
| `confirm` | verdict | confirmed or withdrawn | the author as reviewer |
| `suggest` | kind of problem | methods with past results | nothing; says when there are none |
