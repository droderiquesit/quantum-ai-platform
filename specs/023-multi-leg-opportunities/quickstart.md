# Quickstart: proving Opportunities with Many Legs

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-arbitrage -p qip-execution-engine -p qip-peer-link` passes.
2. `cargo test -p qip-acceptance --test plan_journeys` runs an eight-leg plan through all partial fills and a two-region plan with a cut at each step.
Expected: every state has an action, no loss above reserve, nothing starts on silence.
